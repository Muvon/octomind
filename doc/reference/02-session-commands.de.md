# Referenz der Sitzungsbefehle: Slash-Befehle in der Sitzung

Bediene eine CLI-Sitzung oder baue einen ACP- bzw. WebSocket-Client mit dieser Referenz: jeder Slash-Befehl, seine Argumente und
Ausgabe und die Unterschiede zwischen den Transporten.

## Loslegen

```bash
octomind run
```

Gib je Eingabe einen Befehl ein. Die meisten Befehle trennen an Leerraum; `/schedule` unterstützt zusätzlich gequotete `key=value`-Argumente.
Füge hinter Slash-Befehlen keine Shell-Kommentare ein: sie werden zu Argumenten.

```text
/help
/model
/role
/info
```

Tippe in der interaktiven CLI `!`, um die Beschriftung **Shell** und Vorschläge zu sehen. Tippe weiter und drücke Enter, um genau deinen
Befehl auszuführen, z. B. `!git status`. Tab öffnet die Vervollständigung (Enter wählt, Esc schließt). Pfade werden lokal vervollständigt;
Befehlsnamen kommen aus der lokalen zsh, wenn installiert, ohne Nutzer-Plugins. Die Ausführung nutzt das für die Rolle aktivierte MCP-Tool
`shell`, auch eines, das eine Fähigkeit gewährt. Kein Server ist fest einprogrammiert, und das Tippen von `!` gewährt keine
Shell-Berechtigung. Befehl und Tool-Ergebnis bleiben für die nächste Modellanfrage im Sitzungskontext; Enter bittet das Modell nicht um eine
Antwort. Wie andere nicht eingerückte Eingaben wird der Befehl in der CLI-Historie gespeichert. Nutze nicht-interaktive Befehle, keine
Terminal-Editoren. Mit einem führenden Leerzeichen sendest du ein wörtliches `!` als Chat. Mehrzeiliger Text, Markdown-Bilder und Ctrl+G
führen nie einen Befehl aus.

## Befehlsübersicht

| Befehl | Zweck |
|---------|---------|
| `/?` | Alias für `/help` |
| `/help` | Die Hilfeliste des Terminals samt eigener `/run`-Befehle zeigen |
| `/exit` (`/quit`) | Die Sitzung beenden |
| `/clear` | Den Terminalbildschirm leeren |
| `/list [PAGE]` | Gespeicherte Sitzungen auflisten |
| `/new [TITLE]` | Eine frische Sitzung mit einheitlicher Benennung starten (optionaler Titel) |
| `/rename [TITLE]` | Den Titel der Sitzung setzen oder löschen |
| `/info` | Sitzungsstatistik zeigen (Token, Kosten, Cache, Komprimierung) |
| `/status [agents [ID]\|monitors\|jobs]` | Aktuelle Prozessaktivität dieser Sitzung zeigen |
| `/report` | Ausführlicher Nutzungsbericht je Anfrage |
| `/usage` | Nutzung, Kontingente und Guthaben des Octomind-Kontos zeigen |
| `/login` | Bei einem Octomind-Konto anmelden |
| `/share` | Sitzungslog hochladen und die zurückgegebene Freigabe-URL ausgeben |
| `/analyze` | Die Sitzung lokal im Web-Viewer öffnen, ohne Upload |
| `/copy [SCOPE]` | Letzte Antwort kopieren oder einen Bereich: `last`, `assistant`, `user`, `all` |
| `/model [MODEL]` | Modell zeigen oder wechseln (Laufzeit und Sitzungsdatei) |
| `/role [ROLE]` | Rolle zeigen oder wechseln |
| `/effort [LEVEL]` | Reasoning-Effort zeigen oder setzen (Laufzeit und Sitzungsdatei) |
| `/loglevel [LEVEL]` | Protokollstufe setzen (nur Laufzeit) |
| `/context [FILTER]` | Den Gesprächskontext ansehen |
| `/reply [N\|WORDS]` | Den nächsten Prompt mit einer früheren Antwort zitiert beginnen, um sie Punkt für Punkt zu beantworten |
| `/done [INSTRUCTIONS]` | Kontext zwangsweise komprimieren |
| `/image [PATH]` | Ein Bild anhängen (aus Pfad oder Zwischenablage) |
| `/video [PATH]` | Ein Video anhängen |
| `/mcp [ACTION]` | MCP-Server und -Tools ansehen |
| `/run [COMMAND] [INPUT...]` | Einen eigenen Befehl aus der Konfiguration `[[commands]]` ausführen |
| `/prompt [NAME]` | Eine Prompt-Vorlage aus `[[prompts]]` einfügen |
| `/plan [show]` | Den aktuellen strukturierten Plan zeigen |
| `/skill [NAME\|PAGE\|PATTERN]` | Skills auflisten oder umschalten |
| `/schedule [SUBCOMMAND]` | Eine künftige oder wiederkehrende Nachricht planen |
| `/workflow [NAME [INPUT...]]` | Tap-Workflows auflisten, die Definition eines zeigen (nur Name) oder einen mit dem Zeilenrest als Eingabe ausführen |

Befehle, die ein [Plugin](../usage/14-supervisor.de.md) registriert (etwa `/learning` von Besydr), sind nach dieser Tabelle aufgeführt; siehe
[Befehle aus Plugins](#commands-from-plugins).

## Unterstützung je Transport

Jeder Befehl der Übersicht erreicht den gemeinsamen Dispatcher über CLI-Eingabe, ACP-Prompts oder `_octomind/command` und WebSocket-Nachrichten
`type: "command"`. Die Tabelle unten listet Ausnahmen vom gleichen Verhalten; alle übrigen Befehle führen ihren gemeinsamen Handler auf dem
Server aus und liefern dessen typisierte Ausgabe. Die CLI zeigt sie als Terminaltext. ACP-Prompts senden sie als JSON-Text in einer
Agentennachricht; ACP-Erweiterungen liefern `success`, `output` und `error`. WebSocket liefert `status.data` mit `command_type`. Eine
behandelte Ausgabe kann selbst einen Fehler oder `success: false` enthalten; prüfe sie, nicht nur den Transportumschlag.

| Befehle | CLI | ACP | WebSocket-Befehl |
|---|---|---|---|
| `/exit`, `/quit` | Schleife verlassen. | Text mit der Beendigungsanforderung bzw. `{ "action": "exit" }`; Sitzung bleibt registriert. | Sitzung speichern und entfernen; Verbindung bleibt offen. |
| `/new [TITLE]` | Frische Sitzung neu initialisieren. | Setzt neuen Namen und liefert eine Beendigungsanforderung; nutze für ein frisches Gespräch die ACP-Sitzungsanlage. | Setzt neuen Namen, speichert und entfernt die Sitzung; lege zum Weitermachen eine neue an. |
| `/clear` | Renderer leert das Terminal. | Liefert Erfolg; der Client entscheidet, wie er die Oberfläche leert. | Liefert Erfolg; der Client entscheidet, wie er die Oberfläche leert. |
| `/copy`, `/image`, `/video` | Lokale Zwischenablage und Dateien. | Zwischenablage und Dateien des Agenten-Hosts, nicht des Clients. | Zwischenablage und Dateien des Server-Hosts, nicht des Browsers. |
| `/reply [N\|WORDS]` | Beginnt den nächsten Prompt mit dem Zitat. | Liefert das Zitat als JSON-Text bzw. `output`. | Liefert das Zitat in `status.data`. |
| `/done [INSTRUCTIONS]` | Komprimieren, dann Anweisungen verarbeiten, falls angegeben. | Der Prompt-Pfad verarbeitet die Anweisungen weiter; die Erweiterung komprimiert nur und liefert keine Ausgabe. | Status der Komprimierung, dann die zusammengefügten Argumente als Nachricht. |
| `/analyze` | Gibt die Loopback-Bridge-URL aus. | URL zeigt auf den Loopback des Agenten-Hosts. | URL zeigt auf den Loopback des Server-Hosts. |

Die ACP-Erkennung kündigt genau die Befehle an, die der Dispatcher routet (`build_available_commands()` wird in `acp/agent_tests.rs` gegen
`COMMANDS` geprüft), ein Client kann der Liste also vertrauen — einschließlich `/reply`, `/new`, `/rename`, `/status`, `/share`, `/analyze`
und `/workflow`. Die Befehle verbundener Plugins werden ebenfalls angekündigt, sobald das Plugin seinen Handshake beantwortet hat.

Für eine bestehende Sitzung mit der ID `demo` sind dies vollständige Befehlsumschläge:

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

Ersetze `demo` durch die ID aus der Sitzungsanlage. ACP enthält den Schrägstrich; WebSocket ergänzt ihn. Zu Verbindung und Sitzungsanlage
siehe [ACP-Protokoll](../integration/02-acp-protocol.de.md) und [WebSocket-Server](../integration/01-websocket-server.de.md).

## Die aktuelle Sitzung konfigurieren

### `/model [MODEL]`

Das aktuelle Modell zeigen oder ändern. Ohne Argument zeigt es das Modell. Mit Argument wechselt es zum angegebenen Modell im Format
`provider:model`. Die Änderung gilt **zur Laufzeit und wird in der Sitzungsdatei gespeichert** — deine globale Konfiguration bleibt unverändert.

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

Die aktuelle Rolle zeigen oder ändern. Ohne Argument wird sie angezeigt.

Das Argument ist entweder:

- ein **Rollenname** aus `[[roles]]` deiner Konfiguration (vorab geprüft; ein unbekannter Name wird mit `Invalid role` abgelehnt) oder
- ein **Tap-Agentenname** (z. B. `developer`), der Manifest, INPUT/ENV-Platzhalter und Abhängigkeitsskripte auflöst. Eine gleichnamige Rolle in deiner Konfiguration hat Vorrang.

Bei Erfolg wird die Sitzung gespeichert; bei Fehlschlag werden die vorige Rolle und das vollständige Modellprofil wiederhergestellt.

```text
/role developer
/role assistant
```

> Die Standardkonfiguration liefert die Rollen `task_refiner`, `task_researcher` und `reduce`. `developer` und `assistant` oben sind Tap-Agenten.

### `/effort [LEVEL]`

Die Stufe des Reasoning-Efforts zeigen oder ändern. Ohne Argument wird sie angezeigt. Mit Argument setzt du `low`, `medium`, `high`, `xhigh` oder
`max`. Die Änderung wird **in der Sitzungsdatei** gespeichert (nicht global) und von Modellen ohne Denken ignoriert.

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

Ohne Argument zeigt es die aktuelle Stufe und die Optionen. Mit Argument ändert es die Protokollstufe. Optionen: `none`, `info`, `debug`. Das gilt
**nur zur Laufzeit** — es wird nie auf die Disk geschrieben.

```text
/loglevel debug
```

Die Debug-Ausgabe bevorzugt ein kompaktes Ereignis je Anbieterantwort, Nutzungsupdate und Tool-Dispatch. Tool-Parameter stehen auf einer Zeile,
begrenzt auf 200 Token; gewöhnliche Animationsübergänge und volle rohe Anbieterantworten werden nicht ausgegeben.

## Sitzungsverwaltung

### `/help`

Die 30 eingebauten Befehle mit Beschreibungen, eigene `/run`-Befehle und die Befehle verbundener Plugins in eigenem Abschnitt `plugin` zeigen.

```text
/help
```

### `/exit` / `/quit`

Die aktuelle Sitzung beenden. `/quit` ist ein Alias von `/exit`.

```text
/quit
```

### `/list [PAGE]`

Namen, Titel, Erstellzeiten, Modelle, Token-Summen, Kosten und Markierungen der aktuellen Sitzung aller gespeicherten Sitzungen auflisten. Eine
Seite hat 15 Sitzungen; Standard ist 1. Null, ungültige oder zu große Seiten geben einen Fehler.

```text
/list 1
```

### `/new [TITLE]`

- `/new` (ohne Argument) legt eine **neue** Sitzung mit erzeugtem Namen im Format von `octomind run` an: `YYMMDD-basename-HHMM-sessionN`.
- `/new <title...>` legt eine neue Sitzung an und setzt den Titel (wie `/rename`). Der Titel darf Leerzeichen enthalten (alle Argumente werden zusammengefügt).

Dieser Befehl zeigt **keine** Infos zur aktuellen Sitzung — dafür nutze [`/info`](#info).

```text
/new Authentication review
```

### `/rename [TITLE]`

Den Anzeigetitel der Sitzung setzen. Argumente werden mit Leerzeichen zusammengefügt. `/rename` ohne Titel löscht ihn; der Sitzungsname und die
Logdatei ändern sich nicht.

```text
/rename Authentication review
/rename
```

### `/clear`

Den Terminalbildschirm leeren.

```text
/clear
```

## Information und Überwachung

### `/status [agents [ID]|monitors|jobs]`

Die einzige Ansicht für Prozessaktivität der aktuellen Sitzung. Die alten Befehle `/agents` und `/monitor` wurden entfernt.

| Aufruf | Beschreibung |
|-------|-------------|
| `/status` | Knappe Ansicht nur des Aktiven: Agenten, MCP-Hintergrundjobs und Befehlsmonitore |
| `/status agents` | Volle Agentenansicht: laufende Arbeit plus gespeicherte beendete, gescheiterte, abgebrochene und nicht angebundene Tap-Läufe; behält Modell-, Token-, Cache- und Kostendaten, wenn vorhanden |
| `/status agents <id>` | Detailkarte eines Tap-Laufs |
| `/status monitors` | Volle Konfiguration und Laufzeit aktiver Befehlsmonitore |
| `/status jobs` | Voller Live-Status und begrenzte Ausgabe aktiver MCP-ressourcengestützter Jobs |

Tap-Läufe führen eine laufende oder gespeicherte Nutzungsabrechnung. `jobs` gilt für alle MCP-Server: ein Tool muss einen Standard-`ResourceLink` eines
Servers zurückgeben, der die Standardfähigkeit `resources.subscribe` ankündigt, denn nur ein solcher Server kann das Ende eines Jobs melden. Links
anderer Server sind reine Verweise und werden nicht verfolgt. Octomind merkt sich den Ursprungsserver und behandelt die URI als opak. Die volle
Jobs-Ansicht macht je aktiver Ressource einen begrenzten Aufruf `resources/read`. Der Abschluss bleibt ereignisgesteuert über `resources/updated`
und wird automatisch eingefügt.

Der gesamte Statuszustand ist prozesslokal und gilt je Sitzung. Ein fortgesetzter Prozess kann sich nicht wieder an Arbeit des früheren Prozesses hängen.

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

Umfassende Sitzungsstatistik anzeigen:

- Token-Nutzung (Input, Output, gecacht, Reasoning)
- Gesamtkosten und Kosten des Hauptmodells, getrennt erfasst und beim Fortsetzen erhalten
- Was die Sitzung in den letzten 24 Stunden, 7 Tagen und im laufenden Kalendermonat verbraucht hat (Ortszeit): Gesamt- und Hauptmodellkosten
  und die Token des Hauptmodells, aus den Nutzungs-Snapshots im Sitzungslog. Das Terminal zeigt Kosten, Input-, Output- und Cache-Read-Token.
  Andere Clients bekommen `usage_windows` mit `last_24h`, `last_7d` und `this_month`, je mit `cost` und `main_cost` in US-Dollar (`main_cost`
  ist `null`, wenn unbekannt) und `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`
- Gespeicherte Historie der Tap-Agenten und gemeldete Nutzung; frühere Läufe ohne Live-Handle erscheinen als nicht angebunden
- Cache-Ersparnis (Token und buchhalterische Schätzung)
- Komprimierungsstatistik (falls komprimiert wurde)
- Je verbundenem Plugin ein Block mit den Zeilen aus Label und Wert, die es meldet. Besydr zeigt dort Prüfungen, Lehren und Kosten; siehe
  [die Dokumentation von Besydr](https://besydr.com/docs).
- Ein Block `supervisor` mit der eigenen Kostenaufschlüsselung des Plugins, wenn eines sie meldet
- Modellinformationen

```text
/info
```

Ältere Sitzungen ohne separat erfasste Hauptmodellkosten zeigen sie als unbekannt. Strukturierte Tap-Belege stellen historische Lauf-IDs auch nach
der Komprimierung wieder her; vorhandene Kind-Sitzungsdateien liefern ihre Nutzung. Das Laden oder Ansehen der Agentenhistorie zählt ihre Kosten
nicht noch einmal zur Sitzungssumme.

### `/report`

Einen Nutzungsbericht der Sitzung je Anfrage erzeugen: Kosten, Tool-Aufrufe, Zeit von Aufgabe/KI/Tools und die geschätzte Zeit (`human`) und
Energie (`DHE`), die jede Anfrage dich gekostet hat. Eine Zeile, in der ein großes Diff schneller freigegeben wurde, als man es lesen kann, ist mit
`⚠ rubber-stamp` markiert. Die Summenzeile zeigt Stundenzettel-Stunden, Energie gegen das Tagesbudget von 4 DHE und etwaige Warnflags.

`/report day`, `/report week` und `/report month` summieren menschliche Zeit und Energie über interaktive CLI-Sitzungen seit lokaler
Mitternacht, Montag oder dem 1. des Monats, mit Summen je Projekt. `day` listet jede Sitzung; `week` und `month` listen jeden Tag mit seinen
Projekten und markieren Tage über dem Energiebudget. Überlappende Sitzungen werden aufgeteilt statt doppelt gezählt. Mit `here` zählt nur das
aktuelle Projekt.

```text
/report
/report day
/report week here
/report month
```

Wie die Schätzung funktioniert und wie du sie kalibrierst, steht unter [Menschliche Zeit und Energie](../usage/05-sessions.de.md#human-time-and-energy).

### `/usage`

Ausgabenfenster, Speicher- und Netzwerknutzung des angemeldeten Octomind-Kontos zeigen. Das sind Angaben auf Kontoebene; `/info` ist die lokale
Buchhaltung der Sitzung. Ohne Anmeldung liefert der Befehl einen normalen Zustand „nicht angemeldet“ statt zu scheitern.

```text
/usage
```

### `/login`

Die im Browser bestätigte Anmeldung bei Octomind starten. In ACP-artigen Clients liefert es sofort die Verifizierungs-URL und den Code und pollt im
Hintergrund; ein schon angemeldeter Prozess meldet das Konto, ohne einen neuen Ablauf zu starten. Der Abschluss aktualisiert die gespeicherten
OctoHub-Zugangsdaten, die `octohub:auto` nutzt.

```text
/login
```

### `/share`

Das JSONL-Log der Sitzung an den Freigabe-Endpunkt hochladen und die zurückgegebene URL zum Web-Viewer ausgeben (`octomind.run/r/<id>`). Hochgeladen
wird das gespeicherte JSONL-Log mit erfassten Nachrichten, Tool-Aktivität und Buchhaltung.

Die CLI öffnet die URL **nicht** automatisch — ob du klickst, ist deine Wahl.

```text
/share
```

Die Ausgabe enthält die vom Server gelieferte `url` und `id` der Freigabe; ihre Werte vergibt der Freigabedienst.

Überschreibungen per Umgebung:

- `OCTOMIND_SHARE_URL` — `/share` und `/analyze` auf einen anderen Host zeigen (Standard `https://octomind.run`). Nur für eine selbst gehostete Instanz oder einen lokalen Entwicklungsserver nutzen.

### `/analyze`

Die aktuelle Sitzung im Web-Viewer öffnen, **ohne etwas hochzuladen**. Ein winziger HTTP-Server bindet `127.0.0.1` auf einem zufälligen Port; die
ausgegebene URL zeigt auf `octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`, sodass der Browser das JSONL direkt von deinem Rechner holt.

Die Bridge:

- lauscht nur auf Loopback — von anderen Rechnern nicht erreichbar,
- schützt Anfragen nach Sitzungsdaten mit einem je Aufruf erzeugten Token aus 24 Zeichen (wiederverwendbar, solange die Bridge lebt), gesendet im Header `X-Bridge-Token`,
- beendet die vorige Bridge bei erneutem `/analyze` (jedes Mal frischer Port und frisches Token),
- endet mit dem `octomind`-Prozess — kein dauerhafter Zustand und kein Upload.

```text
/analyze
```

Die Ausgabe enthält die Viewer-`url`, den zufälligen Loopback-`port` und in strukturierter Ausgabe ein Token. Öffne die URL auf demselben Rechner
wie Octomind.

Nutze `/analyze` für eine flüchtige, private Durchsicht einer laufenden Sitzung; nutze `/share`, wenn du jemandem einen Link schicken willst.

## Kontextverwaltung

### `/context [FILTER]`

Den Sitzungskontext (Nachrichtenverlauf) ansehen. Filter:

- `all` — Alle Nachrichten zeigen
- `assistant` — Nur Assistant-Nachrichten
- `user` — Nur Nutzernachrichten
- `tool` — Nur Nachrichten mit Rolle `tool`; Assistant-Nachrichten mit Tool-Aufrufen brauchen `assistant` oder `all`
- `large` — Nur Nachrichten mit mehr als 1000 Byte Inhalt

Ein unbekannter Filterwert gibt einen Fehler mit der Liste gültiger Filter.

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

Eine frühere Assistant-Antwort zitieren, um sie Punkt für Punkt zu beantworten. Eine Antwort ist jede nicht leere Assistant-Nachricht, auch der
Fließtext einer Nachricht, die Tools aufgerufen hat; Tool-Aufrufe und -Ausgaben werden nie zitiert. Antworten sind von der neuesten aus
nummeriert:

| Form | Zitiert |
|------|--------|
| `/reply` | Die neueste Antwort (Standard) |
| `/reply N` | Die N-te neueste Antwort; `1` ist die neueste |
| `/reply WORDS` | Die neueste Antwort mit allen Wörtern, in beliebiger Schreibung und Reihenfolge |

Die CLI beginnt den nächsten Prompt mit der Antwort als Markdown-Zitat (`> ` vor jeder Zeile, bei Leerzeilen nur `>`) und einer Leerzeile
darunter. Lösche nicht gebrauchte Zitatzeilen, tippe deine Antwort darunter und drücke Enter; Ctrl+C verwirft den Entwurf. Eine unbekannte Nummer
oder Wörter, die keine Antwort enthält, geben einen Fehler. Andere Clients bekommen `command_type: "reply"` mit `number`, `timestamp`
(Unix-Sekunden), `lines` und dem Text `quote`; bei ihnen wird nichts vorausgefüllt.

Auswählen in der CLI:

- Drücke Tab nach `/reply ` für ein Menü der Antworten, die neueste zuerst. Jede Zeile liest sich wie die Antwort: Sendezeit, Länge und der
  Anfangssatz in einer Zeile, zum Beispiel `4m ago    14 lines  You're right — I can launch…`. Getippte Wörter filtern nach Inhalt, Ziffern nach
  Antwortnummer. Die Wahl einer Zeile lässt `/reply N` im Prompt; Enter zitiert sie.
- Tippe `>` am Anfang einer Prompt-Zeile, um stattdessen einzelne Zeilen zu zitieren. Ein Menü listet die verschiedenen Zeilen aller Antworten,
  die neuesten zuerst, je mit dem Alter ihrer Antwort; getippte Wörter grenzen ein, und die ersten 50 Treffer werden gezeigt. Leerzeilen und
  Zeilen von Code-Zäunen fehlen. Die Wahl fügt `> line` ein und springt in eine neue Zeile, ein weiteres `>` zitiert also die nächste. Ein `>`
  mitten in der Zeile, wie in `->` oder `a > b`, bleibt reiner Text.
- Solange ein Menü Treffer hat, nimmt Enter den markierten Eintrag. Esc schließt das Menü.

Zitierte Zeilen sind im Prompt und in der gesendeten Nachricht gedimmt.

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

Den Gesprächskontext zwangsweise komprimieren, **vorbei an allen automatischen Schwellen-, Abkühl- und Kostenschranken**, und dann den verbundenen
Plugins sagen, dass die Sitzung neu beginnt. Damit holst du manuell Kontext zurück, wenn eine Arbeitseinheit fertig ist.

- Die erzwungene Komprimierung behält keine eingefügten Skills, auch nicht per Umgebung geladene.
- Bevor etwas wegkomprimiert wird, sendet octomind den verbundenen Plugins eine Mitteilung; nach erfolgreicher Komprimierung beginnt die Sitzung für das Plugin neu. Octomind selbst extrahiert keine Lehren mehr; siehe [Lernen](../usage/13-learning.de.md).
- Den aktiven Plan rührt es **nicht** an und committet nicht automatisch.

```text
/done
/done Now review the error handling.
```

## Medien

### `/image [PATH]`

Ein Bild zur KI-Analyse anhängen. Mit Pfad wird die Bilddatei angehängt; ohne Pfad ein Bild aus der Zwischenablage (wirkungslos, wenn keines da
ist). Braucht ein Vision-fähiges Modell.

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

Ein Video zur KI-Analyse anhängen. Braucht ein videofähiges Modell. Ohne Pfad liefert es nach der Modellprüfung den Status ohne Anhang. Beide
Medienbefehle melden Anhangstatus, Pfad und etwaige Fehler; der Anhang geht mit deiner nächsten Nachricht raus.

```text
/video demo.mp4
```

### `/copy [SCOPE]`

Sitzungstext in die Zwischenablage kopieren. Ohne Argument wird die letzte Assistant-Antwort wörtlich kopiert. Ein Bereich wählt mehr der Sitzung
und gibt sie in Sitzungsreihenfolge als markdown-beschriftete Blöcke aus:

| Bereich | Kopiert |
|-------|--------|
| `last` | Die letzte Assistant-Antwort (Standard) |
| `assistant` | Jede Assistant-Nachricht |
| `user` | Jede Nutzernachricht |
| `all` | Nutzer- und Assistant-Nachrichten im Wechsel |

Tool-Aufrufe, Tool-Ergebnisse und vom System verwaltete Einfügungen werden nie kopiert. Liefert Erfolg und Byte-Länge oder `copied: false`, wenn der
Bereich nichts wählt oder die Zwischenablage des Hosts fehlt. Ein unbekannter Bereich gibt einen Fehler mit den gültigen.

```text
/copy
/copy all
```

## MCP und Tools

### `/mcp [ACTION]`

MCP-Server und ihre Tools ansehen. Der Sitzungsbefehl `/mcp` kann Server weder hinzufügen, aktivieren, deaktivieren noch entfernen; er hat genau
diese sechs Unterbefehle:

| Aktion | Beschreibung |
|--------|-------------|
| `/mcp` oder `/mcp info` | Standard: Serverstatus und Tools mit Kurzbeschreibungen |
| `/mcp list` | Tool-Namen nach Server gruppiert |
| `/mcp full` | Volle Tool-Details samt Parametern |
| `/mcp health` | Jeden externen Server der aktiven Rolle jetzt prüfen. Startet einen toten stdio-Server neu und verbindet einen HTTP-Server ohne lebende Verbindung wieder, mit derselben Abkühlzeit und Fehlergrenze wie der Hintergrundmonitor |
| `/mcp dump` | Alle Tools mit Name, Beschreibung und Parameterschemata ausgeben |
| `/mcp validate` | Parameterschemata der Tools prüfen |

Jeder andere Unterbefehl liefert `Invalid MCP subcommand`.

> Die Verwaltung von Servern zur Laufzeit — hinzufügen, aktivieren, deaktivieren, entfernen — macht das **MCP-Tool** `mcp` (das das Modell aufrufen kann), nicht dieser Slash-Befehl.

```text
/mcp full
/mcp health
/mcp validate
```

## Befehle

### `/run [COMMAND] [INPUT...]`

Einen eigenen, im Abschnitt `[[commands]]` definierten Befehl ausführen. Ohne Argument listet er die für die Rolle verfügbaren. Optionaler
nachfolgender Text ist die Eingabe; sonst wird die letzte echte Aufgabennachricht des Nutzers genutzt. Liefert Befehlsname, Ausführungsstatus und
Ergebnis.

Vor der Ausführung prüft `/run` die Ausgabengrenzen von Sitzung und Anfrage. Eine interaktive Prüfung der Sitzungsgrenze kann fragen, ob weiter;
eine abgelehnte Prüfung, überschrittene Anfragegrenze oder ein Prüffehler verhindert die Ausführung.

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> **Mehrstufige Workflows** gibt es sowohl aus der Shell mit `octomind workflow <file.toml>` als auch in der Sitzung mit `/workflow <name> <input>` für Tap-Workflows. Beide Einstiege beschreibt [Workflows](../usage/09-workflows.de.md).

### `/prompt [NAME]`

Eine im Abschnitt `[[prompts]]` definierte Prompt-Vorlage in die Sitzungs-Inbox einfügen; sie wird beim nächsten Schleifendurchlauf **wörtlich** als
Nutzernachricht zugestellt. Ohne Argument listet sie die Vorlagen. Eine Variablenersetzung in Vorlagen gibt es derzeit nicht.

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

Den von der Laufzeit verwalteten strukturierten Aufgabenplan anzeigen.

| Aufruf | Beschreibung |
|-------|-------------|
| `/plan` oder `/plan show` | Aktuellen Plan mit Fortschritt und bei der Komprimierung behaltenem kritischem Wissen zeigen |

**Hinweis**: `/plan` zeigt nur an. Das Modell hat kein Plan-Tool. Ein Plan existiert nur, wenn ein Plugin ihn anlegt, fortschreibt, ändert oder
abschließt; ohne Plugin meldet `/plan`, dass es keinen Plan gibt.

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

Skills aller installierten Tap-Agenten manuell durchsehen. Schalte einen Tap-Skill eines anderen Namensraums mit seinem gelisteten `namespace/name`
um; das lädt nur Anweisungen. Automatische Aktivierung und Vorladen beim Start bleiben auf den Besitzer beschränkt. Siehe
[Skills](../usage/15-skills.de.md).

| Aufruf | Beschreibung |
|-------|-------------|
| `/skill` | Alle Skills auflisten (aktive zuerst, dann alphabetisch), 15 je Seite |
| `/skill <name>` | Einen Skill mit gelistetem Namen umschalten. Unbekannte Namen liefern `Skill not found`. |
| `/skill <namespace>/<name>` | Einen Tap-Skill eines anderen Namensraums im reinen Anweisungsmodus umschalten. |
| `/skill <page>` | Seite N der Skill-Liste zeigen |
| `/skill *pattern*` | Skills nach Glob-Muster filtern |
| `/skill *pattern* <page>` | Seite N der gefilterten Liste zeigen |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

Nutze zum Umschalten einen exakt gelisteten Namen, zum Beispiel:

```text
/skill code-review
```

Dieses Beispiel setzt voraus, dass `code-review` in deiner Skill-Liste steht.

### `/schedule [SUBCOMMAND] [ARGS]`

Direkte Steuerung des eingebauten MCP-Tools `schedule` — eine Nachricht planen, die zu einem künftigen Zeitpunkt oder beim nächsten Leerlauf als
Nutzernachricht eingefügt wird. Dieselben Operationen wie das MCP-Tool, gesteuert aus der Chat-Eingabe. Zum größeren Anwendungsfall siehe
[Geplante Aufgaben](../use-cases/07-scheduled-tasks.de.md).

| Aufruf | Beschreibung |
|-------|-------------|
| `/schedule` oder `/schedule list` | Alle offenen Einträge mit ID, Auslösezeit und Countdown auflisten |
| `/schedule remove <id>` | Einen geplanten Eintrag abbrechen (Aliase: `rm`, `delete`, `del`) |
| `/schedule add message="<text>"` | Einen Einmaleintrag für den nächsten Leerlauf planen (Standard `when="idle"`) |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | Einen neuen Eintrag planen |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | Einen vorhandenen Eintrag ändern (`every="none"` löscht eine Wiederholung) |
| `/schedule help` oder `/schedule ?` | Die Kurzhilfe zeigen |
| `/schedule message="Check progress"` | Kurzform für `add`; ein anfängliches `key=value` bedeutet Hinzufügen. |

`key=value`-Token nehmen Quoting im Shell-Stil, sodass Werte mit mehreren Wörtern gehen: `when="in 1h 30m"`, `message='hello world'`. Unterstützte
Formate für `when`: `idle` (beim nächsten Leerlauf — keine laufenden Taps oder Hintergrundjobs), `now` (sofort), relativ (`in 5m`, `in 1h30m`,
`in 90s`), Uhrzeit (`15:30`, `3:30pm`, `9am` — morgen, wenn vorbei) oder absolut (`2030-03-30 15:30`). `every` nimmt `idle` (bei jedem Leerlauf)
oder dieselbe Dauersyntax wie das relative `when` (`10m`, `1h`, `1h30m`). Fehlen bei `add` beide, ist `when` standardmäßig `idle`.

Beispiele:

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

Ersetze `abc12345` durch eine ID aus `/schedule list`. Die Antwort nennt je Operation eine ID oder Fehlermeldung; Einträge leben im laufenden
Prozess bzw. der Sitzung.

## Befehle aus Plugins

Ein Plugin kann beim Verbinden Slash-Befehle registrieren. Sie erscheinen in `/help` unter einem Abschnitt `plugin` und in der Befehlsliste für
ACP-Clients. Ein Plugin-Befehl, der wie ein eingebauter heißt, hat Vorrang. Octomind schickt die
Argumente an das Plugin und zeigt den Text, mit dem es antwortet; was der Befehl tut, bestimmt das Plugin.

Mit dem Standard-Plugin Besydr listet, zeigt und löscht `/learning` die von Besydr gespeicherten Lehren und verwaltet die erzeugten Regeln und Skills
(`/learning evolution`). Octomind hat kein eingebautes `/learning` mehr. Unterbefehle und Wirkungen dokumentiert Besydr:
[Lernen](https://besydr.com/docs/learning). Ohne verbundenes Plugin existiert der Befehl nicht.

Besydr registriert außerdem `/board`, das die gemeinsamen Boards des Projekts zeigt: `/board` listet die Boards, `/board <board>` seine Einträge
(`page <n>` für spätere Seiten) und `/board <board> <id>` gibt Einträge vollständig aus.

## Häufige Fragen

- **Warum gibt es kein `/learning`?** Den Befehl liefert das Plugin Besydr, er existiert also nur, solange Besydr mit der Sitzung verbunden ist.
  Siehe [Lernen](../usage/13-learning.de.md).
- **Warum ist das Medium noch nicht gesendet?** Anhänge warten auf die nächste Nutzernachricht; sende nach dem Anhängen Text.
- **Warum scheitern copy oder analyze aus der Ferne?** Zwischenablage und Loopback gehören dem Octomind-Host. Nutze die Anhang- bzw.
  Zwischenablagefunktion deines Clients oder `/share`, wenn das Hochladen des Logs gewollt ist.
- **Warum ändert `/plan show` keine Aufgabe?** Plan-Argumente werden ignoriert: der Befehl zeigt nur den Laufzeitzustand.
- **Warum setzte Enter eine Antwortzeile statt meines eigenen `>`-Texts?** Solange das `>`-Menü Treffer hat, nimmt Enter die markierte Zeile.
  Schließe das Menü mit Esc, dann sendet Enter die Nachricht.
- **Warum füllt `/reply` nicht das Eingabefeld meines Editors?** Nur der CLI-Prompt wird vorausgefüllt. ACP- und WebSocket-Clients bekommen das
  Zitat als Daten und entscheiden selbst.

## Quellübersicht

Inventar: [commands.rs](../../src/session/chat/commands.rs). Dispatch und Ausgabevarianten:
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs); die Handler liegen daneben. Transport-Adapter:
[main_loop.rs](../../src/session/chat/session/main_loop.rs), [acp/commands.rs](../../src/acp/commands.rs),
[acp/agent.rs](../../src/acp/agent.rs), [websocket/server.rs](../../src/websocket/server.rs).

## Siehe auch

- [CLI-Referenz](01-cli-reference.de.md)
- [Konfigurationsreferenz](03-config-reference.de.md)
- [Umgebungsvariablen](04-environment-variables.de.md)
- [Lern-Anleitung](../usage/13-learning.de.md)
