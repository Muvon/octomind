# Lang laufende Entwicklung: benannte Sitzungen von KI-Agenten fortsetzen

Mit benannten Sitzungen und Fortsetzen entwickelst du über mehrere Anläufe hinweg weiter, mit gespeicherter Arbeit und gebremstem Kontextwachstum.
Die Anleitung erklärt auch, was eine fortgesetzte Sitzung rekonstruieren kann.

## Eine Aufgabe beginnen und fortsetzen

Benannte Sitzungen speichern rekonstruierbaren Gesprächszustand auf der Disk. Setze dieselbe Sitzung fort, um ihre Aufgabe weiterzuführen; starte
eine andere, wenn du ein unabhängiges Gespräch brauchst.

### Tag 1: die Aufgabe beginnen

```bash
octomind run --name auth-refactor
```

Nenne in deinem Projekt die Aufgabe und ihre Vorgaben ausdrücklich:

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

Beende den Arbeitsabschnitt mit dem Sitzungsbefehl:

```text
/exit
```

Nachrichten und Zustandsänderungen werden beim Arbeiten protokolliert; ein normales Beenden speichert zusätzlich Sitzungsmetadaten. Verlasse dich
nicht darauf, dass abruptes Schließen des Terminals Hintergrundarbeit oder Lehrenextraktion abschließt.

### Tag 2: den gespeicherten Kontext fortsetzen

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

Das aktive Gespräch wird aus dem Log rekonstruiert, samt Komprimierungs-Kontrollpunkten und behaltenem Wissen. Komprimierter Verlauf kommt als
Zusammenfassungen zurück, nicht als jede ursprüngliche Nachricht im Kontext des Modells. Ohne ausdrückliches Tag stellt Fortsetzen die gespeicherte
Rolle wieder her; ein Tag wählt bewusst diese Rolle stattdessen.

### Tag 3: schnell fortsetzen

Den genauen Sitzungsnamen vergessen? Nutze `--resume-recent`:

```bash
octomind run --resume-recent
```

Das wählt die zuletzt geänderte Sitzung, deren Name den Basisnamen des aktuellen Verzeichnisses als **durch Bindestriche begrenztes Segment**
enthält, etwa `-myproject-`. Ein eigener Name wie `auth-refactor` passt vielleicht gar nicht; nutze dafür `--resume auth-refactor`. Verzeichnisse mit
gleichem Basisnamen können dieselben gespeicherten Sitzungen treffen.

Für eine interaktive Auswahl gespeicherter Sitzungen nutze `--resume` ohne Argument (braucht ein Terminal):

```bash
octomind run --resume
```

Oder liste alle Sitzungen:

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## Die Kontextverwaltung konfigurieren

Die automatische Komprimierung ist in der Standardvorlage aktiv. Das sind die ausgelieferten Grenzen aus der Vorlage; setze Felder oberster Ebene vor
jede Tabellenüberschrift in deiner Konfigurationsdatei:

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| Feld | Standard | Bedeutung |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | Obergrenze des Kontexts, zusätzlich durch Modellfenster minus Ausgabereserve begrenzt; `0` nutzt nur die Modellgrenze |
| `compression.threshold` | `120000` | Grundauslöser der Automatik in absoluten Tokens; `0` schaltet die Automatik ab |
| `compression.knowledge_retention` | `25` | Behaltene Einträge kritischen Wissens; `0` schaltet deren Kürzen ab |
| `compression.analysis_findings_max_tokens` | `6000` | Token-Budget für behaltene Analysebefunde; `0` schaltet ihr Behalten ab |

Der Grundauslöser wächst während eines langen autonomen Zuges geometrisch und setzt sich bei einem echten neuen Nutzerzug zurück. Tiefe und
Zeitpunkt der Komprimierung berücksichtigen auch gemessenes Wachstum und erwartete Ersparnis. Gewöhnliche Komprimierung kann im Hintergrund laufen,
während der Agent arbeitet; die Zusammenfassung wird an einer späteren Rundengrenze angewendet. Nahe der Kontextobergrenze wird sie erzwungen und
abgewartet. Liegt der verbleibende Kontext noch immer über der nutzbaren Obergrenze, scheitert die Anfrage, statt einen zu großen Prompt zu senden.

Die automatische Komprimierung bewahrt den laufenden Austausch und aktive Skill-Anweisungen. `/done` nutzt dieselbe Maschinerie als ausdrückliche
Aufgabengrenze: es kann die ganze Aufgabe komprimieren und bewahrt eingefügte Skills nicht. Keiner der Wege garantiert, dass jedes Detail die
Zusammenfassung übersteht. Das Komprimierungsmodell ist getrennt unter `[compression.model]` konfiguriert; die ganze Mechanik steht unter
[Kontextkomprimierung](../usage/08-compression.de.md).

## Eine lange Sitzung betreiben

Sieh dir Verbrauch und die Nachrichten im Kontext an:

```text
/info
/context
/context large
```

`/context large` filtert Nachrichten mit mehr als 1000 Bytes Text. Der Befehl betrachtet den aktiven Kontext, nicht das ganze historische Log.

### Eine Aufgabe abschließen oder die nächste Phase beginnen

```text
/done
```

`/done` erzwingt die Komprimierung, ohne auf automatische Schwellen oder Kostenschutz zu warten. In CLI-Sitzungen hänge die nächste Anfrage an, um
zuerst zu komprimieren und den Text dann als neue Nutzernachricht zu verarbeiten:

```text
/done focus on the API layer and the migration plan
```

Der angehängte Text steuert die Zusammenfassung nicht. Bloßes `/done` kehrt nach der Komprimierung zurück; die Sitzung endet nicht. Auch der
ACP-Prompt-Weg unterstützt angehängte Anweisungen; WebSocket-Befehle und Aufrufe der ACP-Befehlserweiterung nutzen den generischen Handler und
sollten den nächsten Prompt getrennt senden.

Der konfigurierte Befehl `reduce` ist eine eigene ACP-Umformung, unabhängig von der automatischen Komprimierung:

```text
/run reduce
```

Nutze ihn nur, wenn der Eintrag `reduce` in deiner `[[commands]]`-Konfiguration steht wie in der Standardvorlage.

### Verwandte Aufgaben in getrennten Sitzungen halten

Arbeite parallel an verwandten Aufgaben mit getrennten Sitzungen:

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` zeigt gespeicherte Sitzungen an; es wechselt nicht das Gespräch. Beende die aktuelle und setze eine andere fort:

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

Um in einer interaktiven Sitzung frisch zu beginnen, nimmt `/new` einen optionalen **Anzeigetitel** und erzeugt eine neue Sitzungs-ID. Der Titel ist
kein fortsetzbarer Sitzungsname:

```text
/new Investigate the CSRF bug
```

Jede Sitzung hat eigenen Gesprächszustand. Sie erzeugt keinen Git-Branch und isoliert keine Dateien im Arbeitsbaum.

### Mit Agenten kombinieren

Delegiere bei großen Aufgaben gezielte Recherche und halte die Hauptsitzung als Aufgabenprotokoll. Mit dem konfigurierten Agenten
`context_gatherer` der Standardvorlage bitte:

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

Zu Agenteneinrichtung, Tool-Argumenten und Ausführung siehe [Delegation an mehrere Agenten](05-multi-agent-delegation.de.md).

### Wissen über getrennte Sitzungen mitnehmen

Die Komprimierung fasst eine Sitzung zusammen. Das Plugin Besydr, das eine neue Konfiguration standardmäßig aufführt, speichert ausgewählte belegte
Lehren zum späteren Abruf über Sitzungen hinweg, mit Projekt- und Rollendatensätzen und globalen Nutzerregeln. Octomind macht das nicht selbst: ohne
das Plugin gibt es kein Lernen, und seine Einstellungen stehen in der Konfiguration von Besydr, nicht in `config.toml`.

`/done` meldet dem Plugin das Gespräch, bevor es komprimiert wird, sodass die Extraktion aus den ursprünglichen Nachrichten starten kann.
Besydr extrahiert auch bei normalem Sitzungsende; abruptes Schließen des Terminals kann den Client beenden, bevor er das Ende meldet, dann wird aus
dieser Sitzung nichts extrahiert.

Der Abruf fügt dem Kontext der aktuellen Anfrage eine begrenzte Menge Lehren hinzu. Er kopiert weder den ganzen Verlauf einer anderen Sitzung noch
garantiert er, dass jede Lehre abgerufen wird. Mit verbundenem Plugin sieh dir nach der Extraktion die gespeicherten Lehren an:

```text
/learning
/learning show 1
```

Nutze einen von `/learning` gelieferten Index. Wie Lehren entstehen, abgerufen und ausgemustert werden, steht unter
[Lernen über Sitzungen](../usage/13-learning.de.md) und auf der [Lernseite von Besydr](https://besydr.com/docs/learning).

## Fortsetzen und Komprimierung: Fehlersuche

**Warum sagt `/done`, es gebe nichts zu komprimieren?** Sein Kandidatenbereich braucht mindestens drei Nutzer- bzw. Assistant-Nachrichten
(gewöhnliche Komprimierung fünf). Das sind Mindestgrößen des Bereichs, keine am Ende behaltenen Nachrichten. Ein kurzes Gespräch oder ein zweites
`/done` nach bereits komprimierter Aufgabe hat vielleicht keinen zulässigen Bereich.

**Warum wurde meine Sitzung nicht gefunden?** `--resume NAME` verlangt eine vorhandene lesbare Sitzung. Nutze die exakte ID aus `/list` oder der
Auswahl, dasselbe `OCTOMIND_DATA_DIR` und für eigene Namen ausdrücklich `--resume`. Für isolierte Daten:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**Warum fehlen die Tools oder Jobs von gestern?** Fortsetzen rekonstruiert Gesprächszustand, keine laufenden Unterprozesse. Stelle benötigte
Verbindungen neu her und prüfe Arbeit, die beim Stoppen lief. Speichere dynamische MCP-Konfiguration vor dem Beenden, wenn du sie das nächste Mal
willst; siehe [Dynamische MCP-Server](06-dynamic-mcp-servers.de.md).

**Warum muss die KI eine Datei erneut ansehen?** Gespeicherter Gesprächszustand und Zusammenfassungen können einen älteren Checkout beschreiben.
Bitte sie, vor dem Weitermachen die aktuellen Dateien anzusehen, besonders nach Änderungen außerhalb der Sitzung.

## Referenz zur Persistenz

Sitzungen sind Dateien `.jsonl.zst` (zstd-komprimierte JSON-Zeilen), an die nur angehängt wird, im Verzeichnis `sessions` von Octomind:

| Plattform bzw. Überschreibung | Verzeichnis |
|---|---|
| Standard macOS/Linux | `~/.local/share/octomind/sessions/` |
| Standard Windows | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR` gesetzt | `$OCTOMIND_DATA_DIR/sessions/` |

Das Fortsetzen spielt Nachrichteneinträge und Marker wie `SUMMARY`, `COMPRESSION_POINT`, `RESTORATION_POINT`, `KNOWLEDGE_ENTRY` und `COMMAND` nach.
Schnappschüsse von Plan und Zeitplan stellen deren Zustand wieder her.

| Gespeicherter Zustand | Verhalten beim Fortsetzen |
|---|---|
| Nachrichten, Tool-Aufrufe und -Ergebnisse | Rekonstruiert die aktive Sicht nach Komprimierungs- bzw. Wiederherstellungsmarkern |
| Token- und Kostenbuchhaltung | Stellt gespeicherte kumulierte Metadaten und neuere Verbrauchseinträge her |
| Komprimierungswissen | Spielt behaltene Wissenseinträge nach; Zusammenfassungen ersetzen komprimierte Bereiche |
| Zeitpläne | Stellt den neuesten lesbaren `SCHEDULE_SNAPSHOT` wieder her |
| Modell und Rolle | Stellt den gespeicherten Zustand her, vorbehaltlich ausdrücklicher Start-Überschreibungen |
| Bild- und Videoanhänge | Mit ihren Nachrichteneinträgen serialisiert; Verfügbarkeit im aktiven Kontext folgt der Nachrichtenbehaltung |

Laufende Jobs und dynamische Serverregistrierungen sind Laufzeitzustand. Das Speichern eines Gesprächs startet weder einen Hintergrundprozess neu
noch setzt es eine abgebrochene Workflow-Ausführung fort.

Implementierung: [Sitzungs-Wiedergabe](../../src/session/persistence.rs),
[Komprimierung](../../src/session/chat/conversation_compression/mod.rs),
[Komprimierungsbereiche](../../src/session/chat/conversation_compression/range.rs) und
[Standardkonfiguration](../../config-templates/default.toml).

## Siehe auch

- [Sitzungen](../usage/05-sessions.de.md)
- [Kontextkomprimierung](../usage/08-compression.de.md)
- [Adaptives Lernen](../usage/13-learning.de.md)
- [Dynamische MCP-Server](06-dynamic-mcp-servers.de.md)
- [Delegation an mehrere Agenten](05-multi-agent-delegation.de.md)
