# Sitzungen: Agentengespräche fortsetzen und erhalten

Starte, setze fort und untersuche Gespräche mit dem KI-Agenten Octomind aus dem Terminal, und behalte sie über getrennte Läufe hinweg. Die
Anleitung behandelt auch gepipte Läufe, Hintergrundbetrieb, gespeicherte Einstellungen und die Einstiege für ACP- und WebSocket-Clients.

## Sitzungen starten

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

Ohne Argument nutzt `octomind run` das konfigurierte `default`, also `assistant`. Ein Name meint eine Rolle deiner Konfiguration, sonst den
gleichnamigen Tap-Agenten: `developer` startet den Agenten `developer`. Eine gleichnamige Rolle deiner Konfiguration hat Vorrang. Ein Tag ist
`<namespace>`, der Basis-Agent eines Namensraums (`developer`), oder `<namespace>:<variant>`, eine Variante eines privaten Taps (`acme:reviewer`);
`<namespace>:default` ist der Basis-Agent.

## Nur-Lese-Sitzungen

`octomind run <name> --readonly` (und `octomind acp <name> --readonly`) startet eine Sitzung, in der nur Tools angeboten werden und laufen können,
deren MCP-Annotation `readOnlyHint` wahr ist. Ein Tool ohne Hinweis gilt als verändernd, und Shell-Runner deklarieren `readOnlyHint: false`, die
Sitzung hat also keine Shell. Sie kann nicht delegieren, und `/run` und `/workflow` werden verweigert. Von dir konfigurierte Skripte laufen weiter:
Guardrail-Hooks, -Validatoren und -Pipes, `validate`-Skripte von Skills sowie Plugins. Der Modus begrenzt die Tools, die das Modell aufrufen kann, nicht diese Skripte. Im
Code-Modus stehen nur Nur-Lese-Tools im Katalog.

Der Modus ist für die Lebensdauer der Sitzung fest und wird beim Fortsetzen wiederhergestellt, mit oder ohne Flag. `--readonly` beim Fortsetzen
einer schreibbaren Sitzung macht sie ab dann nur lesend.

## Sitzungen fortsetzen

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

Mit Enter setzt du die ausgewählte Sitzung fort. Esc beendet Octomind regulär, ohne eine Sitzung zu
starten, ein Sitzungsprotokoll anzulegen oder eine Modellanfrage zu senden. Gibt es keine gespeicherten Sitzungen,
startet `--resume` direkt eine neue Sitzung.

`--name feature-auth` setzt die Sitzung fort, wenn sie existiert. Ohne ausdrückliches Tag behält eine fortgesetzte Sitzung ihre gespeicherte Rolle;
ein ausdrückliches Tag wählt eine andere. `--resume-recent` durchsucht die Sitzungen des aktuellen Arbeitsverzeichnisses. Bloßes `--resume` braucht
ein interaktives Terminal; Skripte müssen einen Sitzungsnamen angeben.

Gespeicherte Sitzungen listen, 15 je Seite:

```text
/list
/list 2
```

Mitten im Gespräch eine frische Sitzung starten:

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` gibt der neuen Sitzung einen Anzeigetitel. Um die aktuelle Sitzung umzubenennen, ohne den Namen zu ändern, den `--resume` oder
`send` nutzen, verwende `/rename`; ohne Argument wird der Titel gelöscht:

```text
/rename Auth Refactor
/rename
```

## Ausgabeformate

| Modus | Verhalten |
|------|----------|
| Interaktiv (ohne `--format`, TTY) | Terminal-Sitzung mit Farben, Markdown und Animationen |
| `--format plain` | Liest einen Prompt von stdin und läuft nicht-interaktiv; gepiptes stdin wählt die nicht-interaktive Darstellung |
| `--format jsonl` | Läuft nicht-interaktiv und gibt unabhängig vom TTY immer strukturierte JSON-Lines aus. Ideal für Automatisierung. |

Pipe einen nicht leeren Prompt, statt ihn als Positionsargument zu übergeben:

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

Gepiptes stdin wählt auch ohne `--format` den nicht-interaktiven Betrieb. JSONL ist ein Ereignisstrom, kein einzelnes JSON-Ergebnis. Die
Terminalerkennung im plain-Modus nutzt stdin; sie ist kein bedingungsloses Flag zum Entfernen der Farben.

Beispiele zu `--schema` für schemagebundene Schlussantworten stehen unter [Strukturierte Ausgabe](11-structured-output.de.md).

## Daemon-Modus

Halte eine Sitzung im Hintergrund am Leben, damit andere Prozesse Nachrichten einspeisen können:

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

Sende ihr Nachrichten mit `octomind send`:

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

Das `&` der Shell schickt den Prozess in den Hintergrund; `--daemon` lässt ihn nach einem Zug weiterhören. Warte vor dem Senden, bis der Start fertig
ist. Ein erfolgreiches `send` bestätigt die Zustellung, nicht den Abschluss der Arbeit des Modells. Nicht-TTY-stdin muss auch im Daemon-Modus einen
Prompt enthalten; `/dev/null` ergibt einen Fehler wegen leerer Eingabe.

Bei Terminal-stdin kann `--daemon --format jsonl` ohne ersten Prompt starten. `--daemon` ohne `--format` an einem Terminal geht in den
interaktiven Eingabeweg. Für unbeaufsichtigten Betrieb nimm lieber das explizite Pipe-Beispiel oben.

Zur Webhook-Anbindung siehe [Daemon und Hooks](../integration/03-daemon-and-hooks.de.md).

## Sitzungsbefehle

Octomind führt die Slash-Befehle aus, die es kennt. Manche, etwa `/done`, `/run` und `/prompt`, können ein Modell aufrufen. In der
CLI geht ein unbekannter Befehl als gewöhnliche Eingabe an das Modell. Die Argumente jedes Befehls stehen in der
[Referenz der Sitzungsbefehle](../reference/02-session-commands.de.md).

| Bereich | Befehle und konkrete Beispiele |
|---------|--------------------------------|
| Lebenszyklus | `/help`, `/exit`, `/quit`, `/clear`, `/list 2`, `/new Auth Refactor`, `/rename Auth Refactor` |
| Überwachung | `/status`, `/info`, `/report`, `/loglevel debug` |
| Modell und Verhalten | `/model octohub:auto`, `/role assistant`, `/effort high`, `/prompt` |
| Kontext und Komprimierung | `/done`, `/context tool`, `/context large` |
| Antworten | `/reply`, `/reply 2`, `/reply parser fix`, `>` am Anfang einer Prompt-Zeile |
| Medien und Zwischenablage | `/image screenshot.png`, `/video demo.mp4`, `/copy all` |
| Tools und Planung | `/mcp`, `/run`, `/plan`, `/skill`, `/schedule` |
| Konto, Lernen und Ansehen | `/usage`, `/login`, `/share`, `/analyze`; mit dem Plugin Besydr auch `/learning list` |

`/?` ist ein Alias von `/help`.

`/status` ist das Aktivitäts-Dashboard: die Standardansicht ist knapp und zeigt nur Aktives — Agenten, MCP-Hintergrundjobs und Befehlsmonitore.
Nutze `/status agents`, `/status monitors` oder `/status jobs` für die vollen Kategorien. Der Status gilt für den aktuellen Prozess und die Sitzung.

Sieh dir zum Beispiel verfügbare Tools, den aktuellen Plan und die Hintergrundaktivität an:

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`, `/prompt`, `/skill` und `/schedule` ohne Argumente listen ihre Einträge. `/plan` zeigt den Plan; nur ein Plugin kann ihn ändern. `/share` lädt
das Log hoch, sodass du es unter einem Link ansehen kannst. `/analyze` liefert das Log von localhost an den Browser-Viewer aus,
es wird also nichts hochgeladen.

`/workflow` listet Tap-Workflows; `/workflow <name> <input>` führt einen aus — es ruft `octomind workflow <name> --format jsonl` mit der Eingabe auf
stdin auf und gibt die Ausgabe des letzten Schritts zurück. Dateiformat und CLI-Beispiele stehen unter [Workflows](09-workflows.de.md).

## Auf einen Teil einer Antwort eingehen

Nutze `/reply`, um eine frühere Assistant-Antwort Punkt für Punkt zu beantworten. Dein nächster Prompt beginnt mit ihr als Markdown-Zitat; lösche
nicht gebrauchte Zeilen und tippe deine Antwort darunter:

```text
/reply
```

Nach dem Kürzen steht im Prompt zum Beispiel:

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` zitiert die Antwort vor der neuesten, `/reply parser fix` die neueste mit diesen Wörtern. Drücke Tab nach `/reply ` für ein Menü: jede
Zeile zeigt, wann die Antwort gesendet wurde, wie lang sie ist und wie sie beginnt, du wählst also nach Inhalt statt nach Nummer.

Um einzelne Zeilen statt einer ganzen Antwort zu zitieren, tippe `>` am Anfang einer Prompt-Zeile. Ein Menü listet Zeilen der letzten Antworten,
neueste zuerst; tippe Wörter zum Eingrenzen und drücke Enter, um die markierte Zeile einzufügen. Tippe wieder `>` für die nächste, dann schreibe
deine Antwort. Esc schließt das Menü. Das volle Verhalten steht unter [`/reply`](../reference/02-session-commands.de.md#reply-nwords).

## Kosten überwachen

Token-Verbrauch und Ausgaben verfolgen:

```text
/info
/report
```

`/info` zeigt:

- Token-Zahlen (Input, Output, gecacht, Reasoning)
- Die aufgelaufenen Sitzungskosten; `/report` liefert die ausführliche Nutzungsaufschlüsselung
- Kosten und Token der letzten 24 Stunden, 7 Tage und des laufenden Kalendermonats
- Geschätzte Cache-Ersparnis
- Token-Mittelwerte je Tool, je Antwort, je Anfrage (Input) und je Komprimierung (jeweils nur, wenn nicht null)
- Statistik der Cache-Marken (System-, Tool- und Inhaltsmarken, nicht gecachte Token)
- Komprimierungsstatistik (falls komprimiert wurde)
- Zeiten je Anfrage und Zug sowie ein Block Zeilen von jedem Plugin, das die Statusanfrage beantwortet

Die eigene Aufschlüsselung der Modellaufrufe des Plugins wird auch im Kostendatensatz der Sitzung gespeichert, unter `supervisor_accounting`.

Ändere diese Wurzelschlüssel vor jedem Tabellenkopf, um USD-Schwellen zu setzen (beide standardmäßig `0.0`, aus):

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

Die Sitzungsschwelle fragt Terminalnutzer, ob es weitergehen soll, und setzt bei Zustimmung ihren Kontrollpunkt zurück; gepipte Eingabe und
ACP/WebSocket lehnen automatisch ab. Die Anfrageschwelle stoppt weitere Arbeit für die aktuelle Anfrage. Diese Prüfungen nutzen erfasste Ausgaben,
ein Anbieteraufruf kann also vor der nächsten Prüfung eine Schwelle überschreiten.

## Menschliche Zeit und Energie

`/report` schätzt auch, was die Sitzung *dich* gekostet hat: die belegten Stundenzettel-Stunden und die verbrauchte mentale Energie. `/report day`,
`/report week` und `/report month` summieren das über deine interaktiven CLI-Sitzungen seit lokaler Mitternacht, Montag oder dem 1. des Monats, je
Tag und Projekt; mit `here` zählt nur das aktuelle Projekt.

```text
/report
/report day
/report week here
/report month
```

Je Anfrage ist `human` die Zeit, die sie dich beschäftigte, `DHE` ihre Energie in Deep-Hour-Äquivalenten (1 DHE ist eine Stunde tiefes Coden vor der
KI-Zeit; das Tagesbudget sind 4 DHE), `lines` die vom Lauf geänderten Zeilen und `read`, wie viel von deren Lesezeit du vor deiner nächsten Nachricht
aufgewendet hast — `unread` bei der letzten Antwort. Die Zeilen unter der Tabelle teilen deine Zeit in Code-Review, Dialog und Verhaltensprüfungen
sowie Warten und listen Warnflags.

### Warum zwei Zahlen

Schreibt ein Agent den Code, wandert deine Arbeit vom Schreiben zum Spezifizieren und Prüfen, und Zeit taugt nicht mehr als Maß für Aufwand: eine
Stunde Agentenausgaben zu prüfen erschöpft mehr als eine Stunde Handcodieren, und eine Stunde Warten auf einen Agenten viel weniger. Stundenzettel
brauchen die Stunden (**Zeit**); deine Belastungsgrenze braucht den Abfluss (**Energie**). Ein Tag kann 8 Stunden verbuchen, während seine Energie
mittags schon das Tagesbudget erreicht.

Selbstauskünfte sind hier unzuverlässig — Entwickler waren in einer randomisierten Studie mit KI 19% langsamer und glaubten, 20% schneller zu sein
(METR 2025) —, deshalb werden beide Zahlen aus dem Sitzungslog berechnet, statt erfragt.

### Wie die Zeit geschätzt wird

Jede echte Nutzernachricht beginnt einen Zug. Der Agentenlauf dauert bis zu seiner letzten Assistant- oder Tool-Nachricht vor deiner nächsten
Eingabe; Slash-Befehle und eingefügte Systemnachrichten sind keine Züge.

1. **Zugschätzung.** Lesen des sichtbaren Textes des vorigen Laufs mit 238 Wörtern/min (Brysbaert 2019), Prüfen seiner geänderten Zeilen mit 6,7 Zeilen/min, etwa 400 Zeilen/h (Cohen 2006), und Tippen deiner Eingabe mit 52 Wörtern/min (Dhakal et al. 2018), plus `think_overhead_min`.
2. **Aktive Zeit** vor einer Eingabe ist die Lücke seit dem Ende des vorigen Laufs, gedeckelt auf `deliberation_factor` × die Schätzung: eine längere Lücke heißt, du warst weg oder woanders, eine kurze (eingefügter Text) bleibt kurz. Die erste Eingabe einer Sitzung wird ab dem Öffnen gemessen. Nach dem letzten Lauf wird das Lesen seines Textes addiert — schon, wenn du `/report` direkt nach der Antwort ausführst; seine geänderten Zeilen bleiben `unread` bis zu deiner nächsten Nachricht.
3. **Überschneidung.** Aufmerksamkeit läuft einspurig. Wo sich aktive Intervalle paralleler Sitzungen überschneiden, werden die Minuten zu gleichen Teilen auf sie verteilt.
4. **Warten.** Zeit ohne aktives Intervall, während ein Lauf läuft, zählt als Warten, aber nur `attention_window_min` nach deiner letzten Eingabe in diese Sitzung. Ein langer autonomer Lauf kostet dich Start und Prüfung, nicht seine Dauer. Zeit ohne beides ist Leerlauf und zählt nicht.

Die Zeit einer Sitzung setzt sich aus ihren aktiven Minuten und den Warteminuten zusammen, und die Tagessumme zählt keine Minute doppelt. Zeiträume werden Tag für Tag
berechnet, da Energiebudget und Flags täglich gelten. Das Projekt ist der Verzeichnisname im Sitzungsnamen (`YYMMDD-<project>-HHMM-<id>`); eine mit
eigenem `--name` gestartete Sitzung ist ihr eigenes Projekt.

### Code-Review oder Verhaltensprüfung

Was du liest, wird gemessen, nicht angenommen. Die Zeit vor deiner nächsten Nachricht deckt zuerst das Lesen des Agententextes, Entscheiden und
Tippen ab (mit der Reserve `deliberation_factor`); nur was bleibt, zählt als Lesen des geänderten Codes, bis zu den 400 Zeilen/h, die es braucht.
Eine kurze Antwort nach großer Änderung ist eine **Verhaltensprüfung** — du vertraust dem Ergebnis, führst es aus oder liest die Zusammenfassung — und
zeigt ein niedriges `read`; eine lange ist ein **Code-Review** und zeigt bis zu 100%. Du weißt, was du getan hast; der Bericht zeigt beide Teile
nebeneinander, und für die Wahl der Verhaltensprüfung wird nichts markiert.

### Wie die Energie geschätzt wird

Minuten des Codelesens zählen mit `review_weight`; Dialog, Spezifikation und Verhaltensprüfungen mit 1; beaufsichtigtes Warten mit `wait_weight`.
Jeder Wechsel zwischen parallelen Sitzungen ohne 10-Minuten-Pause kostet `switch_cost_dhe`.

Prüfen wiegt mehr als Schreiben, weil das Validieren von Ausgaben Wachsamkeitsarbeit ist: die Entdeckungsrate sinkt innerhalb von 15–30 Minuten,
und die Arbeit ist anspruchsvoll und belastend statt passiv (Mackworth 1948; Warm, Parasuraman & Matthews 2008). Ein automatisiertes System zu
überwachen ist oft schwerer, als die Aufgabe selbst zu erledigen (Bainbridge 1983). Generative KI verlagert Aufwand vom Erzeugen zum Verifizieren
(Lee et al. 2025), die Prüflast erklärt teilweise Stress und Ermüdung, die sich bei KI-Coding-Assistenten über Aufgaben aufbauen (When Help Hurts,
CHI 2026), und die Aufsicht über KI-Werkzeuge jenseits der eigenen Kapazität erzeugt eine eigene mentale Erschöpfung („AI brain fry“, Bedard et al.
2026).

Das Budget von 4 DHE folgt den rund 4 Stunden pro Tag, die Spitzenkönner in bewusstem Üben durchhalten (Ericsson, Krampe & Tesch-Römer 1993). Mit
den Standardgewichten erreichen 1,5 h Spezifikation plus 1,25 h Review diesen Wert.

### Flags

| Flag | Erscheint, wenn | Grundlage |
|------|------------|-------|
| `rubber-stamp` (Zeile) | Ein Lauf änderte 50+ Zeilen, und deine nächste Nachricht kam in unter 30% der Zeit, die allein das Lesen des Agententexts und die Antwort brauchen | Die Beschäftigung mit Agentenausgaben sinkt im Verlauf einer Aufgabe (Catalan et al. 2026) |
| Deep block | Aktive Intervalle ohne 10-Minuten-Pause über mehr als 90 Minuten aneinandergereiht | Review-Sitzungen von 60–90 Minuten (Cohen 2006); 10-Minuten-Pausen setzen den Stressaufbau zurück (Microsoft WorkLab 2021) |
| Over budget | Die Energie übersteigt 4 DHE | Ericsson, Krampe & Tesch-Römer 1993 |

Ein Rubber-Stamp ist keine Verhaltensprüfung: er heißt, eine große Änderung wurde freigegeben, bevor auch nur ihre Zusammenfassung gelesen sein
konnte — genau dann liefert Ermüdung Fehler aus.

### Kalibrieren

Lese-, Prüf- und Tippgeschwindigkeit sowie Flag-Schwellen sind feste Forschungswerte. Die sechs `[timing]`-Schlüssel (siehe
[Konfigurationsreferenz](../reference/03-config-reference.de.md#timing)) sind erste Schätzwerte, die je Person angepasst werden sollen:

1. Erfasse 5–10 Arbeitstage lang die Zeit je Aufgabe von Hand mit einem Timer, den du bei jedem Aufgabenwechsel umschaltest, und notiere am Tagesende einen Ermüdungswert (NASA-TLX oder 1–10).
2. Passe `think_overhead_min`, `deliberation_factor` und `attention_window_min` an, bis die Sitzungszeiten aus `/report day` zum Protokoll passen; ziele auf einen medianen Fehler je Aufgabe von unter 15%.
3. Halte das Gewicht für Dialog und Spezifikation bei 1 und passe `review_weight`, `wait_weight` und `switch_cost_dhe` an die Ermüdungswerte an.

### Grenzen

- Arbeit außerhalb von Sitzungen — Doku lesen, in der IDE prüfen, Meetings — bleibt unsichtbar.
- Geänderte Zeilen sind die Zeilen der eigenen Änderungen des Agenten, wie ein Editor mit Zeilen-IDs (octofs `text_edit`, `batch_edit`) sie meldet. Diffs, die der Agent nur liest, etwa `git diff` in einer Shell, zählen nicht, und per `shell` geschriebene oder komplett angelegte Dateien sind unsichtbar.
- Lese- und Tippgeschwindigkeit sind Bevölkerungsmittel; komplexer Code liest sich langsamer als 400 Zeilen/h.
- `/report day` zählt nur Sitzungen, die ein Mensch aus der interaktiven CLI gesteuert hat. Tap-Läufe, Workflow-Schritte, einmalige `octomind run`-Prompts und ACP-/WebSocket-Sitzungen bleiben außen vor, weil ihre Prompts oft von einem anderen Agenten kommen; damit fehlt auch eine Person, die in einem ACP-Editor tippt. Vor Einführung der Markierung zuletzt genutzte Sitzungen fehlen ebenfalls.
- Die Energiegewichte sind Hypothesen, keine Messungen, und eine Zahl verschmilzt exekutive Last (Review, Spezifikation) mit anderen Arten von Ermüdung.
- Die Schätzung ist für Selbstberichte und Teamnormen gedacht. Als Minutenüberwachung würde sie Verhalten ändern und nicht mehr messen, was sie zu messen vorgibt.

### Literatur

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity. <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*. <https://doi.org/10.1145/3772318.3791176>

## Modell und Verhalten anpassen

Einige Befehle ändern Laufzeiteinstellungen, ohne deine globale Konfiguration anzufassen:

- `/model <provider:model>` wechselt das aktive Modell und **speichert es in die Sitzungsdatei**, beim Fortsetzen wird es also wiederhergestellt. Deine globale Konfiguration ändert sich nicht.
- `/effort <level>` setzt den Reasoning-Effort der Sitzung (`none`, `low`, `medium`, `high`, `xhigh`, `max`) und speichert ihn ebenfalls in die Sitzungsdatei. Er entspricht dem Feld `reasoning_effort` und wird von Modellen ohne Denken ignoriert. Siehe [Konfiguration](03-configuration.de.md).
- `/loglevel <none|info|debug>` ändert die Ausführlichkeit nur für die laufende Sitzung. Es wird **nie** in Sitzungsdatei oder globale Konfiguration gespeichert.

```text
/model octohub:auto
/effort high
/loglevel debug
```

## Multimodal (Vision)

Bilder zur KI-Analyse anhängen:

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

Nutze einen vorhandenen Bildpfad. Liegt ein Bild in der System-Zwischenablage, hänge es ohne Pfad an:

```text
/image
Describe this image.
```

Unterstützte Bildformate: PNG, JPEG, GIF, WebP. Bilder über 5 MiB werden abgelehnt, und Bilder werden automatisch so verkleinert, dass sie in
1568x1568 passen.

Videos anhängen:

```text
/video demo.mp4
Summarize the actions in this video.
```

Nutze einen vorhandenen Videopfad. `/video` braucht einen Pfad; ohne Argument wird nach der Modellprüfung nichts angehängt. Unterstützte
Videoformate: mp4, mov, avi, webm, mkv, m4v, 3gp. Videos über 100 MiB werden abgelehnt. Interaktiv kann `Ctrl+V` auch eine kopierte Videodatei oder
ein Bild der Zwischenablage anhängen.

Anhänge werden an deine **nächste** Nachricht angehängt, statt sofort gesendet zu werden, und Vision- bzw. Video-Unterstützung hängt vom aktiven Modell ab.
Mit `/model` prüfst du das Modell oder wechselst zu einem Vision-fähigen.

## Kontextverwaltung

Wachsen Sitzungen, verwalte den Kontext, um Kosten zu steuern:

| Befehl | Wirkung |
|---------|--------|
| `/done` | Kontextkomprimierung erzwingen; mit dem Plugin Besydr auch die Extraktion von Lehren starten |
| `/context` | Aktuellen Kontext ansehen (wie `/context all`) |
| `/context all` | Alle Nachrichten zeigen |
| `/context assistant` | Nur Assistant-Nachrichten zeigen |
| `/context user` | Nur Nutzernachrichten zeigen |
| `/context tool` | Nur Tool-Nachrichten zeigen |
| `/context large` | Nachrichten mit mehr als 1000 UTF-8-Byte Inhalt zeigen |

Ein unbekannter Filter liefert einen Fehler mit den gültigen Filtern.

Die automatische Komprimierung läuft auch, während Sitzungen wachsen. Siehe [Komprimierung](08-compression.de.md).

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` umgeht die Schwellen der automatischen Komprimierung und hält die Sitzung offen. Mit dem Plugin Besydr läuft die Extraktion von Lehren
asynchron auf dem Transkript vor der Komprimierung; die Lernliste aktualisiert sich vielleicht nicht sofort.

## Projektanweisungen

Der Loader für `AGENTS.md` und ein Beispiel für Projektanweisungen sind unter
[Konfiguration](03-configuration.de.md#projektanweisungen-und-vorlagenvariablen).

## Einen ACP- oder WebSocket-Client verbinden

Konfiguriere einen ACP-Client so, dass er diesen Befehl über stdio startet:

```bash
octomind acp developer --name editor-session
```

ACP legt Sitzungen an, wenn der Client sie anfordert. Der Ablauf des Clients steht unter [ACP-Protokoll](../integration/02-acp-protocol.de.md). So
startest du einen WebSocket-Server für einen Client:

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

Browser-Clients brauchen ihre exakte Origin in der Erlaubnisliste, zum Beispiel:

```bash
octomind server --allow-origin http://localhost:3000
```

Die JSON-Nutzlasten für Sitzungen und Nachrichten stehen unter [WebSocket-Server](../integration/01-websocket-server.de.md). Welche Befehle verfügbar
sind und wie der Lebenszyklus wirkt, hängt vom Transport ab; die interaktiven Mitschnitte dieser Anleitung zielen auf die CLI.

## Speicherung der Sitzungen

Sitzungen liegen in `~/.local/share/octomind/sessions/` (unter Windows `%LOCALAPPDATA%\octomind\sessions\`). Jede Sitzung ist eine
zstd-komprimierte JSONL-Logdatei namens `<session_name>.jsonl.zst`, an die nur angehängt wird. Jede Zeile ist ein eigener zstd-Frame mit Nachrichten,
Tool-Aufrufen, Kosten- und Token-Snapshots und Komprimierungsmarken — die Datei wächst also mit der Sitzung, statt neu geschrieben zu werden.

`OCTOMIND_DATA_DIR` ändert das übergeordnete Datenverzeichnis. Laufzeitprozesse, Monitore und MCP-Verbindungen müssen nach einem Neustart neu
initialisiert werden; das Speichern eines Gesprächs bewahrt laufende Prozesse nicht.

`octomind run` und `/new` erzeugen Namen wie `261226-project-1539-red-power` im Format
`YYMMDD-<basename>-HHMM-<word>-<word>`. `basename` ist der Name des Arbeitsverzeichnisses. Mit `--name` wählst du
den Namen selbst. Skripte können die zurückgegebene `session_id` an `--resume` übergeben. Ältere Namen bleiben
unverändert gültig.

Nimm beim Sichern oder Verschieben von Sitzungen `sessions/handles/` (die Zuteilungszähler) und `sessions/archive/` (archivierte Nachrichten,
Indizes und Karten der Blocknamen) mit. Das ist dauerhafter Zustand, kein wegwerfbarer Cache.

Um eine gespeicherte Sitzung anzusehen, setze sie fort und öffne den lokalen Viewer:

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

Ist `zstd` installiert, dekomprimiere das Log, bevor du es an Textwerkzeuge gibst (Unix-Standardpfad):

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## Fehlerbehebung

**Warum stoppte die Antwort?** Prüfe mit `/info` die erfassten Ausgaben und mit `/status` aktive Arbeit. Mit `Ctrl+C` brichst du eine laufende
Operation ab; die interaktive Eingabe verlässt du mit `/exit` oder `Ctrl+D`.

**Warum meldet `send` keine laufende Sitzung?** Eine gespeicherte Sitzungsdatei reicht nicht. Starte oder setze zuerst die benannte Sitzung fort,
warte auf die Initialisierung und sende aus derselben Rechner- und Nutzerumgebung.

**Warum wird ein Anhang abgelehnt?** Prüfe Pfad, Größe und die Bild- bzw. Videounterstützung des aktiven Modells. Hänge zuerst an, sende dann deinen
Text; Anhängen allein fordert keine Antwort an.

## Siehe auch

- [Rollen](06-roles.de.md)
- [Referenz der Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Komprimierung](08-compression.de.md)
- [Daemon und Hooks](../integration/03-daemon-and-hooks.de.md)
