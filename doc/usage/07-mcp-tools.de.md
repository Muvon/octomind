# Referenz der MCP-Tools: MCP-Server zu deinem CLI-Agenten hinzufügen

Nutze diese Referenz, um MCP-Server zu Octomind (einem MCP-Client) hinzuzufügen und die Tools deiner CLI-Agentensitzung zu prüfen. Sie behandelt
eingebaute Steuerungen, Tap-Fähigkeiten, externe MCP-Server und projektlokale Tools.

## Loslegen

Starte eine Sitzung und sieh dir ihre tatsächlichen Tools an:

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` zeigt die von deinen aktivierten Servern angekündigten Schemata. Die JSON-Beispiele unten sind Argumente für das genannte MCP-Tool, keine
Slash-Befehle; wo mehrere Objekte stehen, mache je Objekt einen Tool-Aufruf.

## Architektur

Octomind liefert drei eingebaute MCP-Server (`core`, `orchestration`, `runtime`) und einen automatisch entdeckten Server `local` für
Projektskripte:

| Server | Typ | Beschreibung |
|--------|------|-------------|
| `core` | builtin | Abruf aus dem Sitzungsgedächtnis (`recall`, wenn attention oder governance an ist, `context` in Agenten, die `tap` gestartet hat) und `code` (Skripte, die externe Tools aufrufen; siehe [unten](#externe-tools-aus-skripten-aufrufen-tool-code)) |
| `orchestration` | builtin | Delegation (`tap`), geplante Nachrichten bzw. Tool-Aufrufe (`schedule`) und Ereignisströme (`monitor`) |
| `runtime` | builtin | Die laufende Sitzung ändern: MCP-Server hinzufügen (`mcp`), Skills laden (`skill`), Fähigkeiten aktivieren (`capability`) |
| `local` | builtin | Projektlokale Shebang-Skript-Tools, automatisch aus `<workdir>/.agents/tools/` entdeckt. Siehe [Lokale Tools](17-local-tools.de.md). |

Dateisystem-Tools kommen von externen Servern wie `octofs`; Octomind implementiert sie nicht. Um sie zu aktivieren, nutze eine
installierte Fähigkeit (ein benanntes Bündel von MCP-Servern aus einem Tap) oder konfiguriere den Server selbst.

Die Planung macht ein Plugin (Besydr, wenn installiert und aktiv) statt eines MCP-Tools. Octomind bewahrt den Planzustand, den das Plugin schreibt,
und zeigt ihn mit `/plan`. Siehe [Besydr-Plugin](14-supervisor.de.md).

Weitere Server fügst du per `[[mcp.servers]]` als Typ `http` oder `stdio` hinzu.

## Externe MCP-Server konfigurieren

### HTTP-Server hinzufügen

Ersetze den Endpunkt durch deine Server-URL und setze vor dem Start von Octomind `CUSTOM_API_TOKEN` auf das ausgestellte Token. Füge `auto_bind`
hinzu oder verweise in deiner Rolle auf den Server, damit er sichtbar wird.

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` geht mit jeder Anfrage mit. Werte dürfen `{{ENV:KEY}}`-Platzhalter nutzen; ein Server, dessen Platzhalter auf ungesetzte oder leere
Variablen zeigen, kann nicht verbinden und wird als Startfehler protokolliert. Ein konfigurierter `Authorization`-Header wird unverändert genutzt und
schaltet die OAuth-Erkennung für den Server ab; ohne ihn führt Octomind die MCP Authorization Discovery (RFC 9728) aus und versucht die
OAuth-Anmeldung, wenn der Server sie verlangt.

Setze das von deinem Server ausgestellte Token vor dem Start in der Umgebung:

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### Stdio-Server hinzufügen

Dieses Beispiel braucht dein installiertes Python-MCP-Modul `my_mcp_server`. `env` gibt Werte an das Kind weiter, `cwd` setzt sein
Arbeitsverzeichnis. Ersetze diese installationsspezifischen Werte durch deine.

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

Bei Tool-Aufrufen ist `timeout_seconds` eine Leerlauf-Frist, keine Grenze der Gesamtlaufzeit: jede MCP-Fortschrittsmeldung setzt sie zurück. Aufrufe
sind zusätzlich absolut auf das 20-Fache dieses Werts gedeckelt. Während du eine Frage des Servers zum Aufruf beantwortest (siehe
[Fragen des Servers](#fragen-des-servers-elicitation)), ruhen beide Fristen: die Leerlauf-Frist beginnt neu, wenn die Frage schließt, und der absolute
Deckel rückt um die Dauer ihrer Offenheit hinaus. Nach einem Timeout können Abschluss und Nebenwirkungen unbekannt sein, prüfe also den Zustand vor
einer Wiederholung; wähle für von Natur aus lange Arbeit lieber eine engere Operation, einen Hintergrund- bzw. Monitor-Workflow oder eine
MCP-Task.

### Fragen des Servers (Elicitation)

Ein MCP-Server kann dich mitten in einem Tool-Aufruf um Eingabe bitten: eine Erstattung bestätigen, eine Umgebung wählen, ein fehlendes Detail
ergänzen oder eine Anmeldeseite öffnen. Das ist MCP-Elicitation. Octomind beantwortet sie, wo immer ein Mensch da ist:

| Wo die Sitzung läuft | So antwortest du |
|---|---|
| Interaktive CLI (`octomind run`) | Eine Abfrage im Terminal: eine Zeile je Feld mit Typprüfung, dann `Send? [Y/n]`. Ctrl+C bricht ab. URL-Fragen zeigen die volle URL und ihre Domain und öffnen erst nach Bestätigung. |
| WebSocket-Client (`octomind server`) | Der Client bekommt ein `elicitation`-Frame und antwortet, wenn er mit der Fähigkeit `elicitation_v1` gebunden ist ([WebSocket-Server](../integration/01-websocket-server.de.md)). |
| ACP-Client (`octomind acp`) | Als ACP `elicitation/create` weitergereicht, wenn der Client `clientCapabilities.elicitation` angekündigt hat ([ACP-Protokoll](../integration/02-acp-protocol.de.md)). |

Die Frage wird ohne Nachfrage **abgelehnt**, wenn niemand antworten kann: gepipte und `--format`-Läufe, Subagenten und Hintergrundaufgaben, Clients,
die nicht zugestimmt haben, und Aufrufe, die Octomind keiner Sitzung zuordnen kann (siehe unten). Deine Antwort — annehmen mit Werten, ablehnen
oder abbrechen — geht unverändert an den Server zurück. Eine offene Frage endet als `cancel`, wenn ihr Tool-Aufruf endet, die Sitzung schließt oder
der antwortende WebSocket-Client die Verbindung trennt, ohne dass ein anderer übernimmt.

Server mit MCP 2026-07-28 geben ihre Frage als Teil des Aufrufergebnisses zurück, sie erreicht also immer die richtige Sitzung. Ältere Server
schieben sie während des Aufrufs: über HTTP trägt sie den zugehörigen Aufruf, über stdio nicht, wenn also Tool-Aufrufe mehrerer Sitzungen auf
denselben stdio-Server warten (ein Daemon mit mehreren Clients), wird die Frage abgelehnt, statt die Sitzung zu raten. Octomind bietet älteren Servern das
Protokoll 2025-11-25 an, das erste mit URL-Fragen.

### Automatisch an Rollen binden

Nutze exakte Rollen-Tags. Dieses Beispiel aktiviert den Server für jede der gelisteten Rollen:

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### Tool-Filter

Nutze die von deinem Server angekündigten Namen; `search` und `get_record` unten sind beispielhafte servereigene Namen.

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### Überschreibungsdateien (mcp-*.toml)

Dateien namens `mcp-*.toml` haben eine besondere Ladereihenfolge — sie laden **nach** allen anderen `*.toml`-Dateien, unabhängig vom Alphabet. So
überschreiben sie zuverlässig gleichnamige Server.

**Anwendungsfall: dynamische Server speichern**

Nutzt du `mcp(action="persist", name="my_server")`, schreibt Octomind:

- Datei: `<config_dir>/mcp-my_server.toml`
- Inhalt: volle Serverkonfiguration; aktivierte Server bekommen `auto_bind = ["<current_role>"]`, deaktivierte löschen es

Beim nächsten Start lädt diese Datei nach allen anderen, sie

1. überschreibt also jeden vorhandenen Server namens `my_server` (bei gleichem Namen hat der letzte Vorrang)
2. bindet automatisch an die Rolle, die gespeichert hat, falls der Server beim Speichern aktiviert war

**Beispiel einer gespeicherten Überschreibungsdatei:**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Dieser Server steht dem Tap-Agenten `developer` beim nächsten Start automatisch zur Verfügung.

## Tools des Core-Servers

### Planung durch ein Plugin

Ein vom Modell aufrufbares MCP-Tool `plan` gibt es nicht. Fokussierte Aufgaben werden direkt ausgeführt. Der Plan kommt von einem Plugin wie Besydr,
das den Plan ändert, den octomind für die Sitzung bewahrt. Mit diesem Sitzungsbefehl siehst du die aktuelle Checkliste:

```text
/plan
```

### `recall` — archivierte Komprimierungsblöcke abrufen

`recall` wird nur angekündigt, wenn die Komprimierungs-attention oder ihre governance-Schicht aktiv ist. Es nimmt `ids`, ein Array aus einem oder
zwei Sitzungs-Handles wie `block17` (oder alten `b:<hex>`-IDs), die komprimierte Einheiten `<folded_state>` nennen, sucht sie im Archiv der
aktuellen Sitzung und liefert ihre Rollenlabels und den Originaltext (umgebender Leerraum entfernt). Unbekannte IDs und Sitzungen ohne
Archiv ergeben Fehler; größere Abrufe brauchen einen weiteren Aufruf. Kopiere eine echte ID aus deiner Zusammenfassung in diese Nutzlast:

```json
{"ids": ["block17"]}
```

Die gezeigte ID veranschaulicht das Format; ersetze sie durch eine in deiner Sitzung genannte Block-ID.

## Tools des Orchestration-Servers

### `context` — das Gespräch hinter einer Delegation durchsuchen

Ein Agent, den `tap run` im selben Arbeitsbereich gestartet hat, kann durchsuchen, was die Agenten über ihm gesehen haben: deine
früheren Entscheidungen, Diskussionen des Assistenten und ausgewählte Belege. Übergib `query` und optional `scope` (`ancestors`, `parent` oder `root`) und `limit` (Standard 5, höchstens 12).
Die Ergebnisse enthalten Quellenlabel, Vorfahrentiefe, Referenz und den exakten Ausschnitt. Prüfe die lexikalischen und semantischen
Abdeckungs-Flags, bevor du ein leeres Ergebnis als endgültig wertest.

Die Suche sieht das Gespräch jedes Vorfahren nur bis zu dem Moment, in dem er den Lauf abgeschickt hat. Das Fortsetzen eines Laufs
behält diese Grenze. Mit `tap send` schickst du einem laufenden
Agenten neue Anweisungen. Mit `recall` und einer Block-ID holst du exakt archiviertes Material der aktuellen Sitzung.

Bricht der Elternteil ab und entfernt einen Zug, schließt die Vorfahrensuche ihn aus, auch für bestehende Freigaben.

### Tool `tap`: Agenten aus Taps ausführen

Delegiere Arbeit an einen über einen Tap installierten Agenten (z. B. `developer`). Jeder Agent bringt eigenen System-Prompt, Modellvorlieben und
MCP-Toolkit mit. Mit `tap` gibst du eine fokussierte Aufgabe ab, beobachtest Laufendes und stoppst einen Lauf. Die Laufzeit ordnet dem Prompt einen
Agenten zu. Der Aufrufer kann auch mit `role` einen nennen.

Ein Agent, der die Fähigkeit `orchestration` deklariert, kann auch Kopien seiner selbst starten: `role` auf den eigenen Namen setzen, oder ohne
`role`, wenn er keinen anderen Agenten erreicht. Jede Kopie ist eine frische Sitzung desselben Agenten ohne Gedächtnis des Gesprächs des Aufrufers.
Mehrere schreibfähige Kopien können gleichzeitig an unabhängigen Teilen laufen, jede an eigenen Dateien. Eine Kopie kann keine weiteren Kopien starten; ihr `run` liefert
einen Fehler, der sie anweist, ihren Teil selbst zu erledigen.

**Parameter:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `action` | string, erforderlich | `run`, `create`, `persist`, `unpersist`, `list`, `stop`, `send`, `capability`, `workflow` |
| `prompt` | string | Aufgabe für `run` (die Laufzeit ordnet sie einem Agenten zu), Nutzernachricht für `send` oder Fähigkeitsabsicht für `capability`. Für diese Aktionen erforderlich. |
| `role` | string | Zu startender Agent für ein neues `run` ohne Zuordnung: ein Agentenname (`developer`) unter den erreichbaren. Optional. Beim Fortsetzen mit `session` ignoriert. Für `persist` und `unpersist`: das von `create` gelieferte Tag. |
| `readonly` | boolean | Mit `run` startet `true` das Kind in einer Nur-Lese-Sitzung: nur Tools mit wahrer MCP-Annotation `readOnlyHint` werden angeboten und laufen, das Kind hat also keine Shell und kann nicht delegieren. Optional, Standard `false`. Ein Lauf behält den Startmodus: `true` zusammen mit `session` bei einem schreibbar gestarteten Lauf ist ein Fehler. |
| `session` | string | Lauf-ID (z. B. `tap-developer-red-door`). Für `stop` und `send` erforderlich. Bei `run` setzt sie einen vorhandenen Lauf fort, statt einen neuen zu starten. |
| `workdir` | string | Arbeitsverzeichnis der Rolle. Optional — Standard ist das der Elternsitzung. |
| `name` | string | Kleingeschriebener Slug als Rollenname für `create`; Workflow-Name für `workflow`. |
| `description`, `system` | strings | Für `create` erforderlich: einzeilige Beschreibung und System-Prompt. |
| `model` | string | Optional. Bei `create` das Standardmodell der Rolle; weglassen erbt das konfigurierte. Bei `run` überschreibt es das Modell einer neuen oder fortgesetzten Kindsitzung, ohne die Rolle zu ändern. Beim Fortsetzen weglassen behält das gespeicherte Modell. |
| `effort` | string | Optional, nur `run`: `none`, `low`, `medium`, `high`, `xhigh` oder `max`. Überschreibt den Reasoning-Effort einer neuen oder fortgesetzten Kindsitzung. Weglassen nutzt den Rollenwert; ein fortgesetzter Lauf behält den Startwert. |
| `tools` | array of strings | Optionale Tool-Namen für `create`. Ohne `tools` keine Tools. Jeder Name muss ein Tool sein, das der Ersteller jetzt aufrufen kann; Tools der Server orchestration, runtime und local sowie `code`, `search_tools`, `context` lassen sich nicht gewähren. |
| `input` | string | Eingabetext für `workflow` (mit `name` erforderlich). |

| Aktion | Beschreibung |
|--------|-------------|
| `create` | Einen privaten Spezialisten für die Sitzung definieren und sein Tag `<namespace>:<name>` zurückgeben. Eine Basis-Tap-Rolle erzeugt im eigenen Namensraum, eine lokale Konfigurationsrolle im Namensraum `personal`. Varianten, Kopien und Nur-Lese-Läufe können keine Rollen erzeugen, speichern oder löschen. Gleicher Name in der Sitzung ersetzt die Definition. |
| `persist` | Eine in der Sitzung erzeugte Rolle ohne Rückfrage im persönlichen Tap speichern (wie `mcp persist`). Übergib das Tag von `create` als `role`. Erneutes Speichern überschreibt. Spätere Sitzungen finden die Rolle: `run` kann sie zuordnen, `role` sie nennen. Abgelehnt, wenn ein anderer Tap das Tag liefert, es ein Alias ist oder eine von dir von Hand im persönlichen Tap abgelegte Datei so heißt. |
| `unpersist` | Eine mit `persist` gespeicherte Rolle aus dem persönlichen Tap löschen. Übergib ihr Tag als `role`. Nur Rollen im Namensraum des Aufrufers lassen sich löschen; von Hand abgelegte Dateien bleiben. |
| `run` | `prompt` einem Agenten zuordnen und im Hintergrund starten (oder per `session` einen Lauf fortsetzen, der die ursprüngliche Rolle ohne Zuordnung nutzt). Mit `role` wird dieser Agent ohne Zuordnung gestartet. Liefert sofort `{id, role, title, workdir, message}` und fügt die Antwort später ein. Passt kein Agent, startet nichts, und ein Fehler listet die nächstliegenden. Siehe [Agentenzuordnung](#agentenzuordnung). Das Fortsetzen eines Laufs mit noch laufendem Zug wird mit einem Beschäftigt-Fehler abgelehnt; reihe mit `send` eine Folgenachricht ein, während er läuft. |
| `send` | Einen Nutzerprompt für einen laufenden Agenten dieser Sitzung einreihen. Kehrt sofort zurück; das Kind verarbeitet Prompts der Reihe nach in folgenden Zügen und behält Gespräch und Arbeit. Verlangt nicht leere `session` und `prompt`. Beendete Läufe setzt du mit `run` fort; Workflows nehmen keine Prompts an. Volle Warteschlange oder ein schließender Eingang ergeben einen Fehler. |
| `list` | Alle Läufe der Sitzung zeigen: ID, Rolle, Arbeitsverzeichnis, Status (`running` / `done` / `failed` / `cancelled`), Startzeit. |
| `stop` | Eine laufende Rolle per ID abbrechen. Der Lauf bricht am nächsten Kontrollpunkt ab. |
| `capability` | Die Fähigkeiten (Tool-Bündel) aktivieren, die zum Prompt passen, wie es bei deinen eigenen Nachrichten automatisch geschieht. |
| `workflow` | Einen installierten Tap-Workflow (`name` + `input`) als Hintergrundlauf ausführen; die Ausgabe des letzten Schritts wird später eingefügt. Ohne `name` die installierten Workflows listen. `stop` mit der ID bricht ab. |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

Ersetze die Beispiel-Sitzungs-IDs durch IDs aus `run` oder `list`.

#### Agentenzuordnung

Die Kandidaten sind die vom Aufrufer erreichbaren Agenten. Ein Basis-Agent mit der Fähigkeit `orchestration` erreicht die Varianten seines
Namensraums. Sein Header `# Uses:` ergänzt Agenten: eine kommagetrennte Liste aus `<namespace>`, `<namespace>:<variant>` oder `*` für alle anderen
Agenten samt Varianten. Der Header wird nur bei einem Basis-Agenten gelesen; eine Variante erreicht nur Kopien ihrer selbst. Ein Agent mit dem
Header deklariert die Fähigkeit `orchestration`; im Community-Tap hat `assistant` `# Uses: *`, und andere Agenten listen die Agenten, die Teile ihrer
Arbeit übernehmen. Lies den Header `# Uses:` des Aufrufers für seine aktuellen Übergaben. Ein Agent mit Header startet eine Kopie seiner selbst nur
mit `role` auf seinen Namen; ein Lauf ohne `role` wählt nie den Aufrufer. Ein Aufrufer, der kein Tap-Agent ist, etwa eine Rolle deiner lokalen
Konfiguration, erreicht jeden installierten Agenten.
Die automatische Zuordnung nutzt Kosinus-Ähnlichkeiten des lokalen Embedding-Modells:

1. Titel und Beschreibung jedes erreichbaren Agenten bewerten. Der Sieger braucht mindestens 0.70 Punkte und mindestens 0.08 Vorsprung vor dem erreichbaren Zweiten.
2. Gewinnt kein Header, werden alle Katalog-Agenten neu bewertet: 30% Header-Wert plus 70% des besten Treffers gegen Titel und Beschreibung eines eigenen Skills. Agenten ohne eigene Skills behalten den Header-Wert. Ein Agent startet nur, wenn er erreichbar ist, mindestens 0.62 erreicht und jeden anderen Katalog-Agenten, auch unerreichbare, um mindestens 0.06 übertrifft. Ein Plugin kann das Ergebnis nicht ersetzen und eine Enthaltung nicht überstimmen.

Das Routing vergleicht nur Metadaten; es lädt keinen Skill. Passt nichts, startet `run` nichts und listet zur Diagnose bis zu fünf nächste
erreichbare Header. Nennt der Nutzer oder die Anweisung des Aufrufers eine exakte Rolle, übergib sie direkt, auch nach einem Fehltreffer. Der Name
muss nicht in den Vorschlägen stehen; Tap prüft die Erreichbarkeit. Rate keine Rolle, um eine Übergabe zu erzwingen. Ein `role` außerhalb der
Reichweite wird mit einem Fehler abgelehnt, der die übergebbaren Namen listet. Ein Aufrufer, der keinen Agenten erreicht, bekommt
`No agent matches this task. Do it with the tools you have, or report that it is outside what you can do.`

**Lebenszyklus.** Tap-Läufe leben so lange wie die Elternsitzung. Beim Ende der Elternsitzung werden alle laufenden abgebrochen. Das Rollenmanifest
auf der Disk bleibt unberührt.

**Nicht-interaktiv.** Tap-Läufe laufen nicht-interaktiv, `{{INPUT:KEY}}`- / `{{ENV:KEY}}`-Platzhalter, die sonst stdin fragen würden, liefern also
einen strukturierten Fehler. Löse interaktive Platzhalter auf und liefere erforderliche Umgebungsvariablen vor der Delegation:

```bash
octomind run developer
```

Die anderen Orchestrierungs-Tools sind [`schedule`](#tool-schedule-geplante-nachrichten-und-tool-aufrufe) und `monitor`. `monitor` führt einen
Ereignisstrom-Befehl aus, begrenzt und bündelt Ausgabe-Einfügungen und wird über `/status monitors` angesehen.

Zeitpläne (`schedule1-2`), Monitore (`monitor2`) und genehmigte Skill-Manifeste (`manifest3`) sind innerhalb ihrer Sitzung benannt. Eine
gespeicherte Sitzung reserviert beim Öffnen einen Namensraum für Zeitpläne: ihr zweiter Zeitplan kann `schedule1-2` heißen. Das Fortsetzen behält
vorhandene Zeitplan-IDs und beginnt für neue Einträge einen neuen Namensraum. Eine native MCP-Task im Hintergrund wie `job1-2` trägt eine
Prozess- und eine Aufgabennummer; stoppe sie aus der Sitzung, die sie startete. Vom Server gelieferte Ressourcenlinks behalten ihre URIs.

### Tool `schedule`: geplante Nachrichten und Tool-Aufrufe

Das MCP-Tool `schedule` des Agenten plant entweder eine Nachricht zum späteren Einfügen oder einen direkten MCP-Tool-Aufruf in der aktuellen Sitzung —
zu einem Zeitpunkt oder beim nächsten Leerlauf. Der Slash-Befehl [`/schedule`](../reference/02-session-commands.de.md#schedule-subcommand-args) für Nutzer
bleibt nur für Nachrichten.

**Parameter:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `command` | string, erforderlich | `"add"`, `"list"`, `"remove"`, `"edit"` |
| `message` | string, genau eine Nutzlast für `add` | exakter Text, der beim Auslösen als Nutzernachricht eingefügt wird; schließt `tool_call` aus |
| `tool_call` | object, genau eine Nutzlast für `add` | `{"name":"tool_name","arguments":{...}}`; ein aktiviertes MCP-Tool direkt ausführen, ohne Zug des Elternmodells |
| `when` | string, optional für `add` | Auslösezeitpunkt. Standard `"idle"`, wenn `when` und `every` fehlen. |
| `every` | string, optional | Wiederholungsintervall — der Eintrag plant sich nach jedem Auslösen neu, bis er entfernt wird |

**Formate für `when`** (lokale Zeitzone):

- `"idle"` — löst beim nächsten Leerlauf der Sitzung aus (keine laufenden Taps und Hintergrundjobs)
- `"now"` (sofort beim nächsten Takt des Planers)
- Relativ: `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`
- Uhrzeit heute: `"15:30"`, `"3:30pm"`, `"9am"` (vergangene Zeiten lösen morgen aus)
- Exakt: `"2030-03-22 15:30"`

**Format von `every`** (für Einmaliges weglassen):

- `"idle"` — löst bei jedem Übergang in den Leerlauf aus (mit `when="idle"` oder ohne)
- Dieselbe Syntax wie das relative `when` ohne das Präfix `in` — `"10m"`, `"1h"`, `"1h30m"`
- `"none"` (oder `"off"`) bei `edit` löscht ein vorhandenes Intervall

| Befehl | Pflichtparameter | Beschreibung |
|---------|----------------|-------------|
| `add` | genau eines von `message` oder `tool_call` | Nachricht oder Tool-Aufruf planen. `when` standardmäßig `"idle"`. `description` und `every` optional. |
| `list` | -- | Offene Einträge mit Nutzlasten und Countdown zeigen |
| `remove` | `id` | Künftige Auslösungen per ID abbrechen, nicht schon gestartete Arbeit |
| `edit` | `id` | `when`, `description` oder `every` ändern; `message` oder `tool_call` ersetzt die ganze Nutzlast (führt Argumente nie zusammen). Höchstens eine Nutzlast. Mit `when` wechselst du zwischen Zeit- und Leerlaufmodus. Die ID bleibt gleich. |

- Einmaliger Timer auf Leerlauf — `/schedule edit <id> when="idle"`
- Wiederholter Timer auf jeden Wechsel in den Leerlauf — `/schedule edit <id> when="idle" every="idle"`
- Wiederholte Leerlauferinnerung auf einen 10-Minuten-Takt — `/schedule edit <id> when="in 10m" every="10m"`

Passe beim Moduswechsel für einen wiederkehrenden Eintrag `every` an den neuen Modus an oder beende die Wiederholung mit `every="none"`. Bei einem unpassenden Intervall bleibt der Eintrag unverändert.

Einmalige Einträge lösen einmal aus und verschwinden; wiederholende (`every` gesetzt) planen sich nach jedem Auslösen neu. Idle-Einträge lösen nur
aus, wenn die Antwortschleife im Leerlauf ist UND keine Tap-Läufe oder abgekoppelten Shell-Jobs laufen, Nachrichten unterbrechen also keine laufende
Arbeit. Zeitpläne werden im Sitzungslog gespeichert und beim Fortsetzen wiederhergestellt; bei gestopptem Prozess lösen sie nicht aus.

Direkte Tool-Aufrufe müssen beim Planen und beim Auslösen in der Sitzung verfügbar sein. Das Planen umgeht keine normalen Berechtigungen oder
Guardrails: sie gelten beim Auslösen. Tool-Aufrufe nutzen das beim Planen erfasste Arbeitsverzeichnis, Ergebnisse und Fehler kommen in der
Sitzungs-Inbox an. Zeitpläne sind an die Sitzung gebunden, kein System-Cron. Wiederholende Tool-Aufrufe lassen Takte aus, solange derselbe Zeitplan
beschäftigt ist, statt sich zu überlappen oder anzustellen; ein gestarteter `tap`-Lauf zählt als beschäftigt, bis er endet. Das Entfernen stoppt nur
künftige Auslösungen; brich einen schon gestarteten Lauf mit `tap(action="stop", session="<run-id>")` ab.

Gib für einen wiederholenden Timer `when` und `every` an; ein Intervall allein wird abgelehnt. Gib wiederholenden Nachrichten eine Abbruchbedingung.
Rufe `schedule` auf:

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

Ist `tap` aktiv, plane einen Agentenlauf direkt mit gewöhnlichen `tap`-Argumenten unter `tool_call.arguments` — es gibt keine tap-eigenen
Zeitplanfelder:

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

Nutze `message`, wenn der Eltern-Agent die Aufgabe mit Gesprächskontext deuten soll, bevor er Tools wählt.

### `monitor` — langlebige Ereignisströme

Das Orchestrierungs-Tool `monitor` hat die Aktionen `start`, `list` und `stop`. `start` verlangt ein Inline-`command` und nimmt optional
`description`, `working_directory`, `flush_interval_seconds`, `max_batch_bytes`, `timeout_ms` und `persistent`. Der Befehl läuft einmal über
`sh -c`; stdout geht in begrenzten gebündelten Stapeln in die Sitzungs-Inbox, stderr dient der Diagnose, und ein unerwartetes Ende wird einmal
eingefügt. Monitore gehören der Sitzung, starten nie automatisch neu und stoppen bei ausdrücklichem `stop` oder beim Aufräumen der Sitzung.

| Monitor-Option | Standard | Zulässiger Bereich / Bedeutung |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | `5`–`3600` Sekunden zwischen Zustellungen |
| `max_batch_bytes` | `65536` | `1024`–`1048576` Byte je Stapel behalten |
| `timeout_ms` | `600000` | `1000`–`86400000` ms Lebensdauer |
| `persistent` | `false` | Frist bis Stop oder Aufräumen ignorieren |

Ein Monitor lebt standardmäßig 600000 ms. `persistent = true` entfernt die Frist, das Aufräumen der Sitzung stoppt ihn trotzdem. Für eine
vorhandene Logdatei rufe `monitor` auf (braucht `sh` und `tail`):

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

Stoppe ihn mit der gelieferten ID:

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Tools des Runtime-Servers

Mit diesen Tools fügst du während einer Sitzung Server hinzu oder aktivierst Skills und Fähigkeiten.

### `mcp` — MCP-Server dynamisch verwalten

MCP-Server zur Laufzeit verwalten, ohne die Konfiguration zu ändern.

**Parameter:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `action` | string, erforderlich | `"list"`, `"add"`, `"enable"`, `"disable"`, `"remove"`, `"persist"`, `"unpersist"` |

| Aktion | Beschreibung |
|--------|-------------|
| `list` | Alle Server mit Status und Speicherinfo zeigen |
| `add` | Einen neuen Server registrieren (verbindet noch nicht) |
| `enable` | Tools eines registrierten Servers verbinden und aktivieren. Nimmt ein optionales Array `tools` als Filter je Aktivierung (überschreibt den registrierten; leer oder weggelassen = alle angekündigten Tools). Bei einem schon aktivierten Server kommen die neu passenden Tools zu den offengelegten hinzu. |
| `disable` | Tools des Servers deaktivieren (Konfiguration bleibt) |
| `remove` | Ganz abmelden |
| `persist` | Serverkonfiguration ins Konfigurationsverzeichnis speichern. Ist der Server aktiv, wird er automatisch an die aktuelle Rolle gebunden; ist er deaktiviert, wird `auto_bind` gelöscht (Datei bleibt, lädt aber nicht automatisch). |
| `unpersist` | Die gespeicherte Datei entfernen |

**Parameter von add:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `name` | string | Eindeutiger Servername |
| `server_type` | string | `"stdio"` oder `"http"` |
| `command` | string | Programm (bei stdio) |
| `args` | array | Argumente (bei stdio) |
| `url` | string | Endpunkt (bei http) |
| `timeout_seconds` | number | Timeout je Operation; Tool-Fortschritt setzt diese Leerlauf-Frist zurück, und sie ruht, während du eine Serverfrage beantwortest (Standard: 30) |
| `tools` | array | Tool-Filter (leer = alle, Platzhalter wie `"github_*"`). Auch von `enable` als Filter je Aktivierung akzeptiert. |

Für einen lokalen HTTP-MCP-Server, der schon an diesem Endpunkt hört, rufe `mcp` nacheinander auf:

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill` — Skills aus Taps verwalten

Lokale, Tap-, Agent-Plugin- und MCP-Skills verwalten. Der manuelle Katalog enthält Tap-Skills aller installierten Agenten-Namensräume. Nutze für einen
Skill eines anderen Namensraums das gelistete `namespace/name`. Das lädt nur Anweisungen: keine Fähigkeiten, gebündelten Ressourcen oder
Validatoren. Automatische Aktivierung und Vorladen beim Start bleiben auf den Besitzer beschränkt.

**Parameter:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `action` | string, erforderlich | `"list"`, `"use"`, `"forget"` |
| `name` | string | Bloßer Skill-Name, Tap-Referenz über Namensräume (`namespace/name`) oder serverqualifizierte MCP-Skill-Referenz (erforderlich für `use` und zum Vergessen eines lokalen oder Tap-Skills) |
| `resource` | string | URI einer Zusatzdatei beim MCP-Skill-`use` |
| `manifest` | string | Manifest-Kennung aus dem MCP-Skill-`use`, für Zusatzdateien erforderlich |
| `pattern` | string | Teilstringfilter (für `list`) |
| `offset` | integer | Versatz der Seitenblätterung (Standard: 0) |
| `limit` | integer | Höchstzahl der Ergebnisse (Standard: 20) |

Rufe `skill` auf, um einen installierten Skill zu listen, zu aktivieren und dann zu vergessen. Von außerhalb von `developer` zum Beispiel:

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

Die Aktivierung fügt Anweisungen ein; das Vergessen entfernt den aktiven Eintrag und lässt die nächste automatische Komprimierung den alten Inhalt
aufräumen.

Bei Skills über MCP (SEP-2640) enthält `list` Skills verbundener, für die Sitzung aktivierter Server. Übergib an `use` die serverqualifizierte
Referenz, etwa `docs:skill://release/SKILL.md`. Octomind bittet den Nutzer um Genehmigung und liefert die geprüften Anweisungen als
Tool-Ausgabe. Eine Zusatzdatei liest du mit `use`, demselben `name`, der Datei-URI als `resource` und der gelieferten Kennung `manifest`.
MCP-Skills verlangen ein statisches Manifest und eine Sitzung, die Elicitation beantworten kann. Bestehende Tool-Berechtigungen gelten.

**Skill-Ressourcen:** Skills können Unterverzeichnisse `scripts/`, `references/` und `assets/` enthalten. Beim Aktivieren wird für lokale und
besitzereigene Aktivierung ein Ressourcenkatalog mit absoluten Pfaden geliefert.

> **Hinweis:** der Befehl `/skill` und das Vorladen beim Start laden Skills ohne einen Tool-Aufruf des Modells.

Um beim Sitzungsstart einen installierten Skill erzwungen zu laden, nutze seinen exakten Namen:

```bash
OCTOMIND_SKILLS=code-review octomind run
```

Ersetze `code-review` durch einen installierten Namen; mehrere Namen werden mit Kommas getrennt.

### `capability` — Domänenpakete entdecken und aktivieren

Aktiviere MCP-Serverpakete („Fähigkeiten“) bei Bedarf. Fähigkeiten sind in TOML definierte Gruppen aus MCP-Servern und Tool-Filtern, verteilt über
Taps (`<tap>/capabilities/<name>/<provider>.toml`).

**Parameter:**

| Parameter | Typ / Anforderung | Bedeutung |
|-----------|--------------------|---------|
| `action` | string, erforderlich | `"list"`, `"discover"`, `"enable"`, `"disable"` |
| `name` | string | Name der Fähigkeit (für `enable` und `disable` erforderlich) |
| `intent` | string | Freitext-Absicht für `discover` (z. B. `"I need to query a database"`) |

| Aktion | Beschreibung |
|--------|-------------|
| `list` | Jede installierte Fähigkeit mit Aktiv-Markierung zeigen |
| `discover` | Semantische Suche nach Absicht — Fähigkeiten über 0.2 Kosinus, die besten 5 |
| `enable` | Die MCP-Server einer Fähigkeit registrieren und verbinden (domänenbeschränkt — siehe unten) |
| `disable` | Die Tools einer Fähigkeit trennen (mit Referenzzählung — siehe unten) |

Nutze statt `database-postgres` einen von `list` gelieferten installierten Namen:

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` braucht das Embedding-Modell.** Die semantische Suche bettet deine Absicht mit dem lokalen Embedding-Modell ein
(muvon/octomind-embed). Ist es noch nicht initialisiert, liefert `discover` einen Fehler statt abzuschwächen — warte nach dem Start kurz und
versuche es erneut. Ergebnisse sind auf Kosinus über 0.2 gefiltert und auf die besten 5 begrenzt.

**`enable` ist domänenbeschränkt.** Eine Fähigkeit, deren Manifest sie an Domänen bindet, lässt sich nur aktivieren, wenn die aktuelle Domäne der
Sitzung passt; sonst gibt es einen Fehler. Fähigkeiten ohne Liste `domains` sind universell und überall aktivierbar.

**`disable` zählt Referenzen.** Verweisen mehrere aktive Fähigkeiten (oder die statische Rollenkonfiguration) auf denselben MCP-Server, entfernt das
Deaktivieren einer nur *deren* Tools — der Server läuft für die anderen weiter. Der Serverprozess wird nur ganz beendet, wenn dies der letzte
Verweis war und keine statische Rollenkonfiguration ihn besitzt.

**Automatische Aktivierung.** Fähigkeiten aktivieren sich auch vor jedem API-Aufruf, wenn die Nachricht des Nutzers stark zu den von Hand
geschriebenen Auslösern passt (semantischer Abgleich mit lokalem Embedding, kein LLM in der Schleife). Die Aktivierung nutzt eine
Ähnlichkeitsschwelle von 0.68 mit 0.05 Enthaltungsabstand bei Gleichstand und betrachtet die 3 besten Auslöserwerte; die aktive Menge begrenzt eine
LRU-Verdrängung (weiche Obergrenze 4) nur bei `mcp.code_mode = false`. Den vollen Algorithmus beschreibt
[Token-Effizienz](16-token-efficiency.de.md#deterministische-automatische-aktivierung). Im Code-Modus überspringt die Laufzeit die Aktivierung, wenn die Tools einer
passenden Fähigkeit schon auf den konfigurierten externen Servern der Rolle aufrufbar sind. Rufe sie in einem Skript auf; ein inaktiver Marker
heißt nicht, dass die Tools fehlen.

**Erzwingen beim Start.** `OCTOMIND_CAPABILITIES` aktiviert beim Start eine kommagetrennte Liste von Fähigkeiten. Jeder Wert muss der exakte
Verzeichnis- bzw. Name einer installierten Fähigkeit sein; dieser Weg macht keine semantische Suche, Alias-Erweiterung oder unscharfes Matching.
Erzwungene Fähigkeiten unterliegen weiter Domänen- und Umgebungsschranken. Für eine installierte Fähigkeit namens `database-postgres`:

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## Externe Tools aus Skripten aufrufen (Tool `code`)

Statt eines JSON-Tool-Aufrufs je Schritt kann das Modell ein kurzes Skript schreiben, das die Tools deiner externen MCP-Server (`stdio` oder `http`)
aufruft, auch zur Laufzeit per Tool `mcp` oder Fähigkeit hinzugefügte. Das Tool `code` führt das Skript aus und liefert nur, was es ausgibt oder
zurückgibt. Es gehört zum eingebauten Server `core`.

**Was das Modell bekommt.** Eingebaute Tools (`recall`, `tap`, `mcp`, ...) gehen wie gewohnt mit, plus `code`. Externe Tools gehen nicht als
Tool-Definitionen mit. Die Beschreibung von `code` listet jedes auf einer Zeile: wie man es aufruft, `server.tool({arg: type, ...})` mit
ausgeschriebenen Feldern verschachtelter Objekte und Listeneinträge, dann die ersten Sätze der Beschreibung. Der Text sagt auch, warum ein Skript
mehrere Aufrufe halten sollte: jeder `code`-Aufruf sendet das Gespräch erneut. In einem Skript geben `help("server")` und `help("server.tool")`
bei Bedarf die vollen Beschreibungen aus. Ist kein externes Tool gelistet (keines verbunden oder alle als Definitionen behalten), wird `code` nicht
gesendet.

Wäre die Liste länger als ein Tool-Ergebnis sein darf (`mcp_response_tokens_threshold`, standardmäßig 20.000 Token), geht sie nicht mit jeder
Anfrage mit. Die Beschreibung von `code` nennt dann je Server die Toolzahl, und ein zweites eingebautes Tool, `search_tools`, geht mit. Gib ihm, was
ein Tool tun soll, in eigenen Worten des Modells oder als Name; es gibt die fünf besten Treffer aus, bereit für das nächste Skript; `help("server")`
im Skript listet ebenfalls die Tools eines Servers. Der Abgleich verschmilzt zwei Rankings per Reciprocal Rank Fusion: BM25 über Server, Name,
Beschreibung und Argumentnamen jedes Tools, das die exakten getippten Wörter findet, und Kosinus-Ähnlichkeit von Embeddings aus octominds lokalem
Modell, die ein anders beschriebenes Tool findet („remove a file“ für `delete_path`). Nur die Tools der Rolle werden gelistet und durchsucht. Wie
`code` kommt `search_tools` im Code-Modus, was auch immer die Rolle gewährt, und wird nicht gesendet, solange die ganze Liste passt.

Jeder Aufruf eines gelisteten Tools läuft über ein Skript. Ein Modell darf ihn trotzdem als eigenes Tool schreiben, mit dem gelisteten Namen
(`server.tool`) oder dem eigenen Namen des Tools; octomind wandelt ihn in den gemeinten `code`-Aufruf `return await server.tool({...})` um, bevor er
gezeigt oder ausgeführt wird. Text, der eine Zahl, einen Boolean, null, eine Liste oder ein Objekt schreibt, wird zuerst so gelesen, wie das Schema
ihn typt, weil das Modell ohne Schema schrieb; was dann nicht passt, beantwortet die Typprüfung. Ein Aufruf, der einen Server statt eines Tools
nennt, wird zu `help("server")`, das die Tools listet. Beim ersten Aufruf eines Tools auf diesem Weg bekommt das Modell auch die volle
Beschreibung, und erneut, nachdem eine Komprimierung sie entfernt hat.

**Beispiel.** Zwei Dateien parallel lesen, dann eine Konfigurationsdatei durch mehrzeiligen im Skript geschriebenen Text ersetzen:

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

Der Server `files` und seine Tools stehen für das, was deine Server anbieten. Der `code`-Aufruf nimmt einen Parameter, `script`; es gibt keinen
zweiten für Text.

**Skriptregeln.**
- TypeScript; schlichtes JavaScript ist gültig. `await` und `return` auf oberster Ebene funktionieren.
- Alles, was das Skript braucht, steht darin. Langer oder mehrzeiliger Text (Dateiinhalt, Patches) ist ein Template-Literal, `` `...` ``, mit maskiertem Backtick und `${` wie in jedem TypeScript-Literal.
- `await server.tool({...})` ergibt die Textausgabe des Tools. Ein Tool mit MCP-`outputSchema` ergibt stattdessen sein strukturiertes Ergebnis, aus dem Schema getypt; die Liste zeigt den Typ nach `->`. Ein gescheitertes Tool wirft einen `Error`, ebenso ein Tool, das ein Ausgabeschema deklariert, aber kein strukturiertes Ergebnis liefert. Ruft ein Skript ein solches Tool auf, das der Server noch im Hintergrund ausführt, wirft der Aufruf einen Fehler mit dem Jobnamen, weil es noch keinen Wert hat (siehe [Lang laufende Tool-Aufrufe](#lang-laufende-tool-aufrufe)). `help` listet die Felder eines Ergebnisses, dessen Schema sie beschreibt.
- Der Wert des letzten Ausdrucks oder von `return` ist das Ergebnis. `print(...)` fügt Zeilen hinzu. Text erscheint wie er ist, andere Werte als JSON, mit einer Ausnahme: eine Liste von Texten, von denen mindestens einer mehrere Zeilen hat (die Dateien, die ein `Promise.all` las), wird Text für Text gezeigt, jeder unter einer Zeile mit seiner Position, wie `── 2 of 5 ──`.
- `Promise.all` führt Aufrufe gleichzeitig aus. `sleep(ms)` wartet.
- Keine Imports, Dateien, Netzwerk- oder Prozesszugriffe. Tools sind der einzige Ausgang.
- Grenzen: 256 MB Skriptspeicher, 1 MB ausgegebener und zurückgegebener Text, eine Stunde insgesamt. Ein Skript, das 10 Sekunden rechnet, ohne ein Tool aufzurufen, zu schlafen oder zu enden, wird gestoppt.

**Prüfungen vor dem Ausführen.** Das Skript wird im strict-Modus vom TypeScript-Compiler (Version 6.0.3) typgeprüft. Der Compiler ist in das
Octomind-Binary eingebettet und läuft in einer eingebetteten QuickJS-Engine, Node.js ist also nicht nötig. Ein unbekanntes Tool, ein falsches oder
fehlendes Argument, ein fehlendes `await` oder ein als Liste genutztes Textergebnis lehnt das ganze Skript ab, und kein Tool wird aufgerufen.
Unmittelbar vor jedem Aufruf werden die Argumente erneut gegen das JSON-Schema geprüft. Das erfasst als `any` getypte Werte und den Unterschied zwischen Ganzzahl und Zahl.

Jeder Aufruf eines Skripts durchläuft dieselben Guardrails und die Plugin-Prüfung `tool.before` wie ein direkter Aufruf; Skripte laufen nur in einer
Sitzung, wo diese Prüfungen leben. Scheitert ein Skript auf halbem Weg, sagt der Fehler, welche Tool-Aufrufe liefen. Das Plugin bekommt das
Gespräch gezeigt, wie es beim Start der Runde war, und markiert einen solchen Aufruf mit `script_call_id`, der ID des `code`-Aufrufs. Notizen oder
Planänderungen für einen solchen Aufruf werden am Rundenende angewendet.

**Was der Rest der Sitzung von einem Skript sieht.** Das `code`-Ergebnis führt Protokoll über jeden Aufruf des Skripts: Tool, Argumente, ob er
scheiterte oder verweigert wurde, und die Ausgabe. Die Ausgabe eines Lesevorgangs bleibt nur, wenn das Skript sie ausgab, weil das Modell den Rest
nie sah. Damit:
- zeigt das Terminal je Aufruf eine Zeile unter dem `code`-Aufruf (`▸ server.tool(arguments) ✓`);
- behandelt die Komprimierung eine vom Skript gelesene und ausgegebene oder geänderte Datei wie eine, die das Modell direkt las oder änderte;
- listet das Plugin-Ereignis `tool.after` jeden Aufruf unter seinem `code`-Aufruf in `script_calls`. Ein Plugin kann nur die Ausgabe des `code`-Aufrufs ersetzen: das Skript, nicht das Modell, las die Ergebnisse.

WebSocket-, JSONL- und ACP-Clients bekommen jeden Aufruf, während er passiert: ein `tool_use`-Frame beim Start und ein `tool_result`-Frame mit
voller Ausgabe am Ende, wie bei einem direkten Aufruf. Seine `tool_id` ist `<code call id>:<n>`, wobei `n` die Aufrufe in Startreihenfolge zählt,
damit ein Client sie unter dem `code`-Aufruf zeigen kann.

Einem Server wird gesagt, welche Aufrufe ein Skript macht: octomind sendet `script: true` im Sitzungskontext eines solchen Aufrufs
(`experimental.session` in den Client-Fähigkeiten). Das Ergebnis geht an das Skript, und das Modell sieht nur, was es ausgibt. `octofs` nutzt das:
eine Datei, die ein Skript ansieht, gilt nicht als vom Modell gesehen, sein späteres eigenes Ansehen ist also vollständig. Sonst ist alles gleich,
auch die Zeilen-IDs, die `octofs` an nummerierte Dateizeilen in Shell-Ausgaben (`grep -n`, `nl -ba`) hängt: ein Skript, das solche Zeilen ausgibt,
gibt dem Modell IDs, mit denen es bearbeiten kann.

**Code-Modus abschalten (`code_mode`).** `[mcp] code_mode` (Standard `true`) gilt für jede Sitzung: Hauptsitzung, Agenten, Layer und Workflows. An
wird jedes externe Tool über Skripte erreicht, und `code` ist da, sobald die Sitzung ein externes Tool hat, was auch immer die Server und
`allowed_tools` der Rolle sagen; `allowed_tools` entscheidet weiter, welche externen Tools die Liste zeigt. Kollidieren zwei Skriptnamen eines
Servers, wird das zweite nummeriert (`get_item_2`). Aus geht jedes Tool als schlichte Tool-Definition an das Modell, und es gibt kein `code`-Tool.

```toml
[mcp]
code_mode = false
```

**Bekannte Grenzen.**
- Das erste Skript eines Prozesses wartet etwa eine Sekunde, während der Compiler lädt. Das Laden beginnt im Hintergrund, sobald eine Anfrage das Tool `code` anbietet.

Der eingebettete Compiler wird mit `assets/typescript/vendor.sh` neu gebaut (festgelegte Version, mit Prüfsumme), das die Dateien daneben schreibt.

## Lang laufende Tool-Aufrufe

Ein Aufruf eines MCP-Servers, Projekt-Tools oder `code` kann länger laufen, als seine Runde warten sollte. `[mcp]` `async_yield_seconds` (Standard
`0`, aus) legt fest, wie lange ein Aufruf laufen darf, bevor die Runde ohne ihn beantwortet wird. Der Aufruf wird weder neu gestartet noch
abgeschnitten: er läuft als Job der Sitzung weiter — von `/status` gelistet, wie jeder Job über `monitor` stoppbar — und sein Ergebnis erreicht das
Modell, wenn er endet.

Jobs haben kein Zeitlimit. Während einer läuft, bekommt das Modell nach etwa 3, 9, 21 und 45 Minuten eine kurze Statusprüfung mit der neuesten
Ausgabe, jede Pause doppelt so lang, und entscheidet, ob der Job noch sinnvoll ist. Bald nacheinander fällige Jobs teilen sich eine Prüfung.

Der Aufruf behält seinen Platz in der Reihenfolge des Zuges über die Übergabe hinweg: ein späteres Schreiben wartet auf ein übergebenes, und ein
Lesen beobachtet keines.

Die Übergabe selbst ist für jeden Anbieter gleich: nur was dem Modell über den laufenden Aufruf gesagt wird, unterscheidet sich. Die Einstellung ist
standardmäßig aus; zum Aktivieren:

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

Ein Server kann auf einen Aufruf auch mit einer Task antworten — Arbeit, die er selbst weiterlaufen lässt — statt mit einem fertigen Ergebnis. Eine
solche Task läuft ebenso als Job der Sitzung, auch bei `async_yield_seconds` `0`: das Aufrufergebnis nennt den Job, und das Ergebnis der Task
erreicht das Modell, wenn sie endet.

Was dem Modell gesagt wird, hängt vom Anbieter ab.

**Ein Modell, das asynchrone Tool-Ergebnisse nativ nimmt.** Nur ein Anbieter, der das Modell auf diesem Endpunkt als fähig meldet — die API von
Anthropic tut das über ihre Models API — wird so beantwortet, wie Anthropics
[Make tool calls async](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async) es definiert:

- Das erste Ergebnis ist kurz und sagt, dass der Aufruf noch läuft; es geht mit `tool_result_status: "running"` raus. Eine Anfrage bietet das Tool `wait` nur an, wenn sie auch Tools anbietet und keines schon `wait` heißt — die API lehnt beides zusammen ab, das eigene `wait` eines Servers behält also den Namen.
- `wait` wird gehalten, während ein Aufruf läuft, bis ein Ergebnis kommt, der Nutzer eine Nachricht sendet, der Zug abgebrochen wird oder `timeout_seconds` abläuft, je nachdem, was zuerst. Das Halten überschreitet nie `[mcp] async_max_wait_seconds` (Standard `600`). Ein `wait`, das nicht allein in seiner Antwort steht oder nichts Laufendes findet, wird sofort beantwortet.
- Endet der Aufruf, geht sein Ergebnis als zweites Ergebnis desselben Aufrufs mit `completed` oder `failed` raus. Inhalt ist, was das Tool lieferte, gedeckelt wie jedes Tool-Ergebnis.

**Jedes andere Modell** bekommt ein gewöhnliches Ergebnis, das den Job nennt und sagt, die Ausgabe komme als nächste Nachricht. Sie kommt, als
Zustellung des Jobs: einmal, als Text.

Die Übergabe erfasst einen `code`-Aufruf als Einheit; die Aufrufe darin übergibt octomind nie. Eine Server-Task, die ein solcher Aufruf zurückgibt,
läuft wie bei einem direkten Aufruf als Job der Sitzung: der Aufruf ergibt den Text mit dem Jobnamen, das Skript läuft weiter, und das Ergebnis der
Task erreicht das Modell, wenn sie endet. Das `code`-Ergebnis nennt jeden Job, den seine Aufrufe laufen ließen, ob das Skript den Hinweis ausgab
oder nicht. Ein Tool mit Ausgabeschema hat dann kein strukturiertes Ergebnis, sein Aufruf wirft also.

## Externe Dateisystem-Tools

Octomind lädt die Schemata externer Tools beim Verbinden. Dieses Repository definiert nicht die Parameterverträge von `octofs` oder anderen
Begleitservern; sieh dir deinen installierten Server an, bevor du seine Tools aufrufst:

```text
/mcp full
/status jobs
```

`/status jobs` zeigt auch abgekoppelte Shell-Jobs, die über MCP-Ressourcenlinks entdeckt wurden. Zum Bereitstellen eigener Projektskripte siehe
[Lokale Tools](17-local-tools.de.md).

## Zustandsüberwachung

MCP-Server werden automatisch überwacht:

- Zustandsprüfungen alle 120 Sekunden für externe Server (HTTP und stdio)
- Eingebaute Server gelten immer als gesund
- Nur neustartbare lokale Prozesse starten automatisch neu: stdio-Server. HTTP-Endpunkte werden geprüft, aber nicht neu gestartet (die HTTP-Konfiguration hat keinen Startbefehl).
- Drei aufeinanderfolgende Neustartfehler markieren einen Server als gescheitert; zwischen Versuchen liegen 30 Sekunden Abkühlzeit
- Ein endgültiger Zustand `Failed` wird vom Monitor in Ruhe gelassen; er wird nicht automatisch erneut geprüft oder neu gestartet
- `/mcp health` prüft sofort die externen Server der aktiven Rolle. Es ist nicht nur lesend: es wendet dieselben Regeln wie der Hintergrundmonitor an, ein toter stdio-Server wird also neu gestartet (mit Abkühlzeit und Fehlergrenze), ein HTTP-Server ohne lebende Verbindung neu verbunden, und `Failed`-Server werden übersprungen

## Häufige Fragen

**Warum fehlt ein konfiguriertes Tool?** Prüfe die aktive Rolle, das exakte `auto_bind`-Tag, `server_refs` und Tool-Filter. Ein installierter Server
ist nicht unbedingt aktiviert. Führe aus:

```text
/role
/mcp list
/mcp full
/mcp health
```

**Warum scheiterte die Suche?** Warte, bis das lokale Embedding-Modell initialisiert ist, und wiederhole `discover`; `list` braucht keinen
semantischen Abgleich. Prüfe fehlende Umgebungsvariablen, wenn eine Aktivierung abgelehnt wird.

**Wo liegen gespeicherte Server?** Im Unterverzeichnis `config/` des Datenverzeichnisses. Unter macOS/Linux standardmäßig
`~/.local/share/octomind/config/`, unter Windows `%LOCALAPPDATA%/octomind/config/`. `OCTOMIND_DATA_DIR` verlegt diesen Baum. Für `auto_bind` zählen
exakte Rollennamen.

## Quellenverweise

- [Eingebaute Tools und Routing](../../src/mcp/tool_map.rs)
- [MCP-Konfiguration und Standards](../../src/config/mcp.rs)
- [Laufzeit-Tools](../../src/mcp/runtime/mod.rs)
- [Zeitpläne und Monitore](../../src/mcp/orchestration/mod.rs)
- [Lebenszyklus externer Server](../../src/mcp/health_monitor.rs)
- [Lang laufende Tool-Aufrufe](../../src/session/chat/response/async_calls.rs)

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Lokale Tools](17-local-tools.de.md)
