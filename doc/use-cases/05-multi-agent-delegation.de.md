# Arbeit an Tap-Rollen delegieren

Gib dem Koordinator den Orchestrierungs-Server und das Tool `orchestration:tap`, damit er installierte Rollen im Hintergrund ausführt und Antworten liest.

Um eine installierte Rolle zu starten, rufe `tap` auf:

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind gleicht den Prompt mit dem besten installierten Agenten ab und startet ihn; die Antwort nennt die passende `role` und den `title`. Passt
kein Agent, startet `run` nichts und liefert einen Fehler mit den nächstliegenden. Gibt der Nutzer oder deine Anweisung eine Rolle vor, übergib
genau diesen Namen direkt in `role`. Er muss nicht in den Vorschlägen stehen; Tap startet die gewünschte Rolle oder sagt, warum nicht.

`run` startet im Hintergrund und liefert seine ID. Ist er fertig, kommt sein Ergebnis als neue Nachricht mit ID und Rolle in deiner Sitzung an. Mit diesen Argumenten
siehst du ihn an, schreibst ihm, setzt ihn fort oder stoppst ihn:

```json
{"action": "list"}
```

Während der Agent läuft, sende eine Folgenachricht für seinen nächsten freien Zug. Er arbeitet am aktuellen Zug weiter und bekommt die eingereihte
Nachricht im selben Gespräch:

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

Nach seinem Ende setzt du ihn mit `run` fort:

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

Ein Agent mit der Fähigkeit `orchestration` kann Kopien von sich starten: setze `role` auf seinen eigenen Namen oder lasse `role` weg, wenn er keinen
anderen Agenten erreicht. Füge `"readonly": true` hinzu, um eine schreibgeschützte Kopie zu starten, die erkundet oder prüft, ohne Dateien zu
ändern. Mehrere schreibende Kopien können gleichzeitig auf getrennten Dateien laufen. Eine Kopie kann keine weiteren Kopien starten.

`list` listet Läufe der aktuellen Sitzung, nicht den Katalog installierter Rollen. Ohne `session` bei einer Folgenachricht startet ein neuer Agent. Das
Fortsetzen eines noch laufenden Taps liefert einen Fehler „busy“.

Für den Abgleich muss das lokale Embedding-Modell bereit sein, und `run` liefert einen Fehler, wenn es scheitert. Ein vager Prompt
passt vielleicht zu keinem Agenten. Die Aktion `capability` ist etwas anderes: sie aktiviert die Tools, die dein Prompt braucht, und
startet nie einen Agenten. Passt nichts, liefert sie eine leere Liste statt eines Fehlers:

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## Einen Spezialisten für eine Sitzung erstellen

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` liefert ein Tag der Form `<namespace>:<name>`. Eine Basis-Tap-Rolle erstellt in ihrem eigenen Namensraum; eine Rolle aus deiner lokalen
Konfiguration im Namensraum `personal`. Varianten, Kopien und schreibgeschützte Läufe können keine Rollen erstellen.

Starte das gelieferte Tag mit `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`. Die Rolle ist privat für die Sitzung
ihres Erstellers. Weggelassene Tools heißen keine Tools. `tools` nennt Tools, die der Ersteller jetzt aufrufen kann; Tools der Server orchestration,
runtime und local sowie `code`, `search_tools`, `context` können nicht gewährt werden. Das optionale `model` überschreibt das Modell. Erneutes
Erstellen desselben Namens in der Sitzung ersetzt die Definition.

Der persönliche Tap ist ein lokaler Ordner von Octomind unter `<data dir>/personal-tap/`. Er ist kein Git-Klon und wird nie aus Git aktualisiert.
Gespeicherte Rollen liegen darin unter `agents/<namespace>/<name>.toml`.

Um die Rolle für spätere Sitzungen zu behalten, speichere sie im persönlichen Tap. Eine Genehmigungsabfrage erscheint nicht:
`{"action":"persist","role":"RETURNED_TAG"}`. Spätere Sitzungen finden die gespeicherte Rolle: `run` kann sie abgleichen und `role` sie nennen.
Erneutes Speichern überschreibt. Es wird abgelehnt, wenn ein anderer Tap dieses Tag liefert.

Eine gespeicherte Rolle behält die feste Tool-Liste, mit der sie erstellt wurde. Um Prompt oder Tools zu ändern, erstelle sie mit demselben Namen
neu und speichere erneut. Ein im persönlichen Tap schon gespeicherter Name darf neu erstellt werden; bis zum erneuten Speichern gilt die
Sitzungskopie.

Zum Löschen einer gespeicherten Rolle nutze `{"action":"unpersist","role":"RETURNED_TAG"}`. Nur Rollen deines eigenen Namensraums lassen sich
löschen.

Arbeitsverzeichnis und Nur-Lese-Modus gehören zum Lauf, nicht zur Definition.

## Siehe auch

- [MCP-Tools](../usage/07-mcp-tools.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Rollen](../usage/06-roles.de.md)
- [Eigene Entwicklungsworkflows](03-custom-development-workflow.de.md)
- [Ereignisgesteuerte Webhooks](02-event-driven-agent.de.md)
