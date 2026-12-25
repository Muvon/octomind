# Geplante Aufgaben für KI-Agenten und zeitgesteuerte Nachrichten

Nutze das eingebaute Tool `schedule` oder den Befehl `/schedule` für Erinnerungen, regelmäßige Prüfungen und Folgearbeit in einer laufenden
Sitzung. Diese Anleitung behandelt interaktives Planen, den Daemon-Betrieb und das Fortsetzen gespeicherter Zeitpläne.

## Loslegen

Starte eine interaktive Sitzung und füge direkt eine Erinnerung hinzu:

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

In einer interaktiven CLI-Sitzung bekommt deine Rolle die Tools `schedule` und `monitor` des Servers `orchestration`, außer die
Rolle wurde mit `tap create` angelegt oder dein globales `mcp.allowed_tools` schließt sie aus. Nicht interaktive, ACP- und WebSocket-Sitzungen geben nur, was die Rolle erlaubt; der
Standard-Tap-Agent `assistant` enthält orchestration. `/schedule` geht direkt an den Planer, ohne dass die KI ein Tool aufrufen muss.

Beim KI-Tool verlangt `command="add"` ein `message`. Fehlen `when` und `every`, ist es ein einmaliger Lauf beim nächsten Leerlauf. Ein zeitliches
`every` wie `"10m"` verlangt zusätzlich `when` für das erste Auslösen.

## Folgearbeit planen

Die folgenden Mitschnitte zeigen Prompts und Tool-Argumente der KI, keine wörtlichen Shell-Befehle. Eine geplante Nachricht geht in die
Sitzungs-Inbox (die Warteschlange der ausstehenden Nachrichten) und wird verarbeitet, sobald die Antwortschleife sie nehmen kann; sie unterbricht keine laufende Modellantwort. Sie behält
Zeitplan-Quellmetadaten und ersetzt nicht die aktive Aufgabe des Menschen.

### Einfach: beim nächsten Leerlauf (Standard)

Der einfachste Zeitplan hat gar keine Zeit — er feuert, sobald die Sitzung im Leerlauf ist (keine laufenden Taps oder abgekoppelten Shell-Jobs):

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### Einfach: zeitgesteuerte Erinnerungen

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### Planen nach Uhrzeit

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

Ist die Zeit heute vorbei, feuert er morgen.

### Absolutes Datum mit Uhrzeit

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### Bei jedem Leerlauf wiederholen

Nutze `every="idle"`, um bei **jedem** Leerlauf zu feuern, nicht nur beim ersten:

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

Leerlauf-Planung lässt sich nicht mit einer Uhrzeit kombinieren: ein zeitliches `when` (z. B. `"in 5m"`) zusammen mit `every="idle"` oder ein
zeitliches `every` zusammen mit `when="idle"` wird mit Fehler abgelehnt. Nutze das Schlüsselwort idle in beiden Feldern oder lasse das unnötige weg.

### Wiederkehrende Prüfungen

Nutze `every` für eine eingebaute Wiederholung, statt das Modell bei jedem Auslösen einen neuen Einmalauftrag anlegen zu lassen:

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

Die Rolle braucht Tools, die deinen CI-Dienst ansehen können. Die Planung liefert die Folgenachricht, nicht diese Tools. Wiederholungen behalten
eine stabile ID und laufen, bis sie entfernt oder zu einem Einmalauftrag geändert werden. Hinkt die Verarbeitung hinterher, überspringt das nächste
Auslösen verpasste Intervalle, statt nachzuholen. Gib jeder wiederkehrenden Aufgabe eine Abbruchbedingung.

Für die Ausgabe laufender Prozesse nutze das Tool `monitor` statt eines Timers; siehe [Ereignisgesteuerter Agent](02-event-driven-agent.de.md).
Abgekoppelte Shell-Jobs melden ihren Abschluss schon über die Inbox.

## Zeitpläne verwalten

Nutze die von `list` gelieferten IDs; die IDs hier sind Beispiele, die du durch deine ersetzt.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### Direkte Steuerung: der Slash-Befehl `/schedule`

Dieselben Operationen gibt es als Sitzungsbefehl, du kannst also ohne die KI auflisten, hinzufügen, ändern und entfernen:

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

Werte aus mehreren Wörtern müssen in Anführungszeichen (`when="in 1h 30m"`, `message='hello world'`). Die volle Referenz steht unter
[Sitzungsbefehle](../reference/02-session-commands.de.md).

## Einen Daemon am Laufen halten

Kombiniere es mit dem Daemon-Modus für lang laufende automatisierte Abläufe. Folgst du dem Schnellstart, beende die interaktive Sitzung, bevor du
ihren Namen wiederverwendest:

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

Sende ihm dann mit `octomind send` eine Einrichtungsnachricht über den Sitzungs-Socket:

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

Die KI kann einen Eintrag mit `when="in 30m"` und `every="30m"` anlegen. Eine Sitzung mit `--daemon` bleibt unabhängig von der Warteschlange am Leben
und feuert Einträge unbegrenzt weiter. Wie `octomind send` eine laufende Sitzung erreicht, steht unter
[Daemon und Hooks](../integration/03-daemon-and-hooks.de.md).

## Persistenz und häufige Fragen

**Laufen Zeitpläne weiter, nachdem ich Octomind schließe?** Nein. Änderungen und Auslösungen schreiben nach Möglichkeit, ohne Garantie, einen
`SCHEDULE_SNAPSHOT` ins komprimierte Sitzungslog `.jsonl.zst`. Fortsetzen stellt den neuesten lesbaren Schnappschuss wieder her, aber solange der
Prozess steht, läuft keine Arbeit. Setze per Namen fort:

```bash
octomind run --resume project-monitor
```

**Warum endet ein gepipter Lauf nicht?** Ohne `--daemon` wartet ein nicht interaktiver Lauf, solange Zeitpläne, Monitore, Tap-Läufe
oder abgekoppelte Shell-Jobs offen sind. Ein wiederkehrender Zeitplan kann ihn also unbegrenzt am Leben halten. Interaktive
Sitzungen und Daemon-Läufe leben unabhängig von der Warteschlange. Entferne ungewollte Wiederholungen mit der ID aus `/schedule` oder
`schedule(command="list")`.

**Warum wird `every="10m"` abgelehnt?** Füge `when="in 10m"` für das erste Auslösen hinzu. Kombiniere keine Uhrzeit mit `every="idle"` und kein
`when="idle"` mit einem Zeitintervall. Nutze `24h` für einen Tag; `1d`, `1w` und `10min` sind ungültig.

**Warum fragt eine Leerlauf-Wiederholung immer weiter?** Sie kann nach Ablauf ihrer eigenen Antwort erneut feuern; das ist eine autonome Schleife,
kein Timer. Entferne sie oder nutze `edit ... every="none"`, damit nur noch das nächste Leerlauf-Auslösen bleibt.

**Kann ich einen Zeiteintrag in einen Leerlauf-Eintrag ändern?** Ja, `edit` akzeptiert `when="idle"`. Wiederholt sich der Eintrag
zeitgesteuert, übergib zusätzlich `every="idle"` oder `every="none"`:

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**Welche Zeitzone gilt?** Die lokale Zeitzone des laufenden Prozesses. Eine vergangene Uhrzeit rückt auf morgen; ein absolutes Datum in der
Vergangenheit ist sofort fällig. Lokale Zeiten, die sich nicht eindeutig auflösen lassen, werden abgelehnt.

Auch ACP und WebSocket haben Monitore für Zeitplan bzw. Inbox, die Zeit- und Leerlauf-Einträge ausliefern. Halte deren Sitzungsverbindung bzw.
Prozess am Leben; das ist kein externer Cron-Dienst.

## Referenz der Zeitformate

| Format | Beispiel | Beschreibung |
|--------|---------|-------------|
| Leerlauf | `idle` | Feuert, wenn die Sitzung das nächste Mal im Leerlauf ist (keine laufenden Taps oder Shell-Jobs) |
| Sofort | `now` | Feuert beim nächsten Takt des Planers |
| Relativ | `in 5m` | Minuten ab jetzt |
| Relativ | `in 2h` | Stunden ab jetzt |
| Relativ | `in 1h30m` | Stunden und Minuten kombiniert |
| Relativ | `in 90s` | Sekunden ab jetzt |
| Relativ | `in 2h 30m 10s` | Volle Kombination (Leerzeichen optional) |
| Heute | `9am` | Bloße Stunde im 12-Stunden-Format (Minuten/Sekunden 0) |
| Heute | `15:30` | 24-Stunden-Format (morgen, wenn vorbei) |
| Heute | `3:30pm` | 12-Stunden-Format (morgen, wenn vorbei) |
| Absolut | `2030-03-30 15:30` | Exaktes Datum mit Uhrzeit |

Relative Dauern akzeptieren nur **h** (Stunden), **m** (Minuten) und **s** (Sekunden), beliebig kombiniert (`90s`, `10m`, `1h30m`, `2h 30m 10s`).
Tage oder Wochen gibt es nicht — `1d` ist ungültig.

Das Feld `every` für Wiederholungen nutzt dieselbe Dauergrammatik `h`/`m`/`s` (z. B. `every="10m"`, `every="1h30m"`); es feuert zuerst bei `when`,
dann im Intervall. `every="idle"` wiederholt stattdessen bei jedem Leerlauf.

Implementierung: [Befehle und Zustellung](../../src/mcp/orchestration/schedule/core.rs),
[Zeitparsing und Wiederholungen](../../src/mcp/orchestration/schedule/storage.rs) und
[Parsen des Slash-Befehls](../../src/session/chat/session/commands/schedule.rs).

## Siehe auch

- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Daemon und Hooks](../integration/03-daemon-and-hooks.de.md)
- [Ereignisgesteuerter Agent](02-event-driven-agent.de.md)
- [Lang laufende Entwicklung](08-long-running-development.de.md)
