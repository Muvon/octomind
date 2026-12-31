# Supervisor: Fertigstellungsprüfungen, Planung und Schleifenhinweise kommen jetzt von Besydr

Octomind hat keinen eingebauten Supervisor mehr: Fertigstellungs- und Tool-Prüfungen, Pläne, Schleifenhinweise und Lehren kommen vom
Plugin Besydr. Bis Konfigurationsversion 31 war diese Arbeit samt dem Verdichten langer Tool-Ausgaben Teil von Octomind. **Besydr** ist
ein eigenes Programm, das Octomind als Plugin ausführt. Diese Seite sagt, wie Octomind das Plugin listet und startet, was Octomind weiter selbst
macht und wohin die alten Einstellungen gingen.

## Was ein Plugin ist

Ein Plugin ist ein Programm, dem Octomind Ereignisse sendet (Sitzungsstart, jeder Prompt, vor und nach Tool-Aufrufen, Zugende) und dessen Antworten
Octomind anwendet. Das Protokoll steht unter [Plugins](../integration/05-plugins.de.md) und ist in `src/plugins/` implementiert. Besydr ist das einzige
Plugin, das eine neue Konfiguration führt.

## Was Besydr macht

Die Dokumentation von Besydr beschreibt jeden Teil, seinen Schalter und seine Grenzen:

- [Mechanik](https://besydr.com/docs/mechanics): Fertigstellungsprüfung, Tool-Zulassung, Verdichten großer Tool-Ausgaben, Planmanager, Hinweise bei
  Schleifen und fehlendem Fortschritt, stehende Regeln und die zusätzlichen Zeilen in `/info`.
- [Lernen](https://besydr.com/docs/learning): Lehren über Sitzungen und der Befehl `/learning`. Siehe auch
  [Lernen über Sitzungen](13-learning.de.md).
- [Konfiguration](https://besydr.com/docs/configuration): jede Einstellung von Besydr, auch seine Modelle.

Besydr ist mit Octomind kostenlos und braucht dort keine Lizenz.

## Wie Octomind das Plugin listet und startet

Eine neue Konfiguration hat einen Eintrag im Wurzelschlüssel `plugins`. Es ist eine Inline-Tabelle, sodass der Schlüssel über dem ersten
`[table]`-Kopf von `config.toml` bleibt:

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` heißt, Octomind startet `besydr connect` und spricht über Standardein- und -ausgabe damit. Der Befehl tritt dem Besydr-Server bei,
  den alle deine Clients teilen, und startet ihn, wenn er nicht läuft.
- Ist das Programm `besydr` nicht installiert, lädt Octomind es beim ersten Einsatz aus dem signierten Release, das `install_manifest` nennt. Das
  Release muss mit `install_key` signiert sein, sonst wird nichts installiert. Octomind aktualisiert das Programm nie von selbst.
- Anbieterschlüssel: Besydr liest den von `octomind login` gespeicherten Octomind-Hub-Schlüssel, ein angemeldeter Nutzer muss also nichts setzen.
  Ohne diese Anmeldung brauchen seine zwei Modelle einen anderen Anbieter und Schlüssel: Führe `octomind configure` aus, wähle deinen Anbieter und beantworte die Frage zu Besydr mit `y`. Bis dahin ist Besydr aus. Es sendet keine Modellanfragen, und jede Sitzung sagt beim Start, was fehlt.

Konfigurationen von vor Version 32 bekommen diesen Eintrag beim Upgrade durch Octomind, außer sie führen schon ein Plugin namens `besydr`.

## Abschalten

Füge dem Eintrag `besydr` `enabled = false` hinzu oder entferne ihn. Octomind läuft dann als schlichte Agentenschleife. Einen Schalter
`supervisor.enabled` gibt es nicht mehr. Ein nicht gelistetes oder mit `enabled = false` gelistetes Plugin bekommt nichts.

Um einzelne Teile von Besydr abzuschalten (etwa Verdichten oder Lernen), ändere die Konfigurationsdatei von Besydr, nicht die von Octomind.

## Was Octomind ohne es macht

Mit oder ohne Plugin führt Octomind weiter aus:

- die Agentenschleife, Tools und MCP-Server, Sitzungen und Kostenabrechnung;
- das Komprimieren langer Gespräche, auch `/done`;
- die Regeln in `.agents/guardrails.toml` (siehe [Guardrails](18-guardrails.de.md));
- Speicherung und Anzeige des Plans (`/plan`). Der Agent hat kein Tool zum Ändern des Plans; ein Plugin legt ihn an und führt ihn fort;
- die Statuszeile: der Agent beendet jede Antwort mit einer versteckten Zeile, die seinen Zustand meldet; Octomind liest und entfernt sie vor der
  Anzeige;
- einen harten Stopp für außer Kontrolle geratene Tool-Schleifen: wiederholen `max_identical_rounds` Tool-Runden hintereinander (Standard `10`)
  seit dem letzten neuen Ergebnis schon gesehene Aufrufe und Ergebnisse, endet der Zug mit einem Hinweis, der den wiederholten Aufruf nennt. `0`
  schaltet den Stopp ab. Es ist ein Wurzelschlüssel von `config.toml`, und `-c max_identical_rounds=0` setzt ihn für einen Lauf;
- eigene Regeln dazu, welchen Skill und welche Fähigkeit eine Anfrage aktiviert, welcher Agent eine delegierte Aufgabe bekommt und welche
  Tool-Ergebnisse eine Komprimierung zusammenfasst.

Octomind kann Plugins um Urteile zur Skill- und Fähigkeitsaktivierung und zur Komprimierung bitten. Ohne Antwort bleibt das Ergebnis der Regel.
Die automatische Agentenzuordnung bittet nicht um ein Plugin-Urteil. Siehe [Plugins: judge](../integration/05-plugins.de.md#judge).

Ohne Plugin gibt es keine Fertigstellungsprüfung, keine Zulassungsprüfung für Tools, kein Lernen über Sitzungen, kein Verdichten von
Tool-Ausgaben und keinen Planmanager.

## Wenn das Plugin nicht funktioniert

Antwortet das Plugin auf ein Ereignis nicht, macht Octomind ohne die Antwort weiter und reiht einen Hinweis ein. Ein beschäftigtes Plugin gilt nicht
als tot: während es an einer Antwort arbeitet, sagt es das Octomind, und Octomind wartet weiter, höchstens eine Stunde. Nach drei unbeantworteten
Ereignissen in Folge wird das Plugin 30 Sekunden pausiert und dann beim nächsten Ereignis erneut versucht. Jeder gescheiterte Versuch verdoppelt die
Pause, bis zu 10 Minuten; ein beantwortetes Ereignis beendet sie, mit dem Hinweis `plugin 'besydr' answers again`. Eine geschlossene Verbindung
wird vor dem nächsten Ereignis neu geöffnet. Ein Plugin, das gar nicht gestartet werden kann, ist für die Sitzung aus, und die nächste Sitzung
versucht es wieder.

Octomind gibt einen solchen Hinweis auf stderr aus, nur wenn stderr ein Terminal und das Ausgabeformat nicht `jsonl` ist. Ein pausiertes oder nicht
startbares Plugin wird auch dort gemeldet, wo Hinweise nicht erscheinen: `octomind run` gibt den Hinweis als Fehler auf stderr aus, auch mit
`--format jsonl` oder bei in eine Datei umgeleitetem stderr, und ACP- und WebSocket-Server schreiben dieselbe Zeile in ihre Logdatei. Die Sitzung
läuft ohne das Plugin weiter, bis es wieder antwortet.

## Wohin die alten Einstellungen gingen

Version 32 der Konfiguration entfernte die Tabellen `[supervisor]` (mit allen Untertabellen) und `[decision]` aus `config.toml`. Ihre Einstellungen
stehen jetzt in der Konfigurationsdatei von Besydr, beschrieben auf der
[Konfigurationsseite von Besydr](https://besydr.com/docs/configuration).

Beim Upgrade speichert Octomind die entfernten Tabellen unverändert nach `besydr-carry/supervisor.toml` im Ordner mit `config.toml`. Besydr liest die
Datei einmal beim ersten Lauf und übernimmt die passenden Einstellungen in seine eigene Konfigurationsdatei. Zwei weitere Werte ziehen beim selben
Upgrade um:

- `supervisor.max_identical_rounds` wird zum Wurzelschlüssel `max_identical_rounds`.
- `supervisor.enabled = false` wird zu `enabled = false` am Plugin-Eintrag `besydr`.

Kommandozeilen-Überschreibungen wie `-c supervisor.gate.enabled=false` benennen keine Einstellung von Octomind mehr. Auch das Modell `[decision]` ist
weg, ebenso der Befehl `octomind evaluate`: Octomind hat kein eigenes Evaluationsmodell, und Besydr beantwortet die Urteilsanfragen.

Früher von Octomind gelernte Lehren importiert Besydr beim ersten Lauf.

## Siehe auch

- [Lernen über Sitzungen](13-learning.de.md)
- [Guardrails](18-guardrails.de.md)
- [Token-Effizienz](16-token-efficiency.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
