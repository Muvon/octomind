# Lernen über Sitzungen: Agentengedächtnis zwischen Sitzungen

Das sitzungsübergreifende Lernen speichert deine Korrekturen und Regeln für einen Agenten als Lehren und fügt die passenden einer späteren Anfrage
in den Kontext ein. Octomind macht das nicht mehr selbst. Das Plugin Besydr liefert es. Diese Seite sagt, wie du es bekommst, wie du es abschaltest
und wohin die Einstellungen gingen.

## Woher es kommt

Besydr ist ein eigenes Programm, das Octomind als Plugin ausführt. Eine neue Konfiguration führt es im Wurzelschlüssel `plugins`, und Octomind lädt
das Programm beim ersten Einsatz herunter, wenn es nicht installiert ist. Wie Octomind das Plugin listet und startet und was bei Ausfall passiert,
steht unter [Supervisor](14-supervisor.de.md).

Das Lernen ist in Besydr standardmäßig an. Die Seiten von Besydr beschreiben, was gespeichert wird, wie Lehren extrahiert, abgerufen und
ausgemustert werden und wie du sie ansiehst:

- [Lernen](https://besydr.com/docs/learning): Arten von Lehren, Geltungsbereich, Speicher, Abruf, Aufbewahrung und erzeugte Regeln.
- [Konfiguration](https://besydr.com/docs/configuration): die Einstellungen `[learning]` und `[learning.evolution]`.

## Befehle

Mit verbundenem Besydr registriert das Plugin in der Sitzung `/learning` mit den Unterbefehlen `list`, `show`, `delete`, `clear` und `evolution`.
Sie stehen auf der Besydr-Seite oben. Ohne das Plugin hat Octomind keinen Befehl `/learning`, und der versteckte Befehl `octomind distill` ist weg.

Die Extraktion folgt weiter deiner Sitzung: `/done` bittet Octomind, das Gespräch zu verdichten, und Octomind sagt dem Plugin Bescheid, bevor es
etwas wegkomprimiert.

## Abschalten

Um nur das Lernen abzuschalten, setze `[learning] enabled = false` in der Konfigurationsdatei von Besydr. Um Besydr ganz abzuschalten, setze
`enabled = false` an seinem Eintrag `plugins` in `config.toml` oder entferne den Eintrag. Ohne Plugin behält Octomind von sich aus nichts über
Sitzungen hinweg.

## Wohin die Einstellungen gingen

Die Tabellen `[supervisor.learning]` sind seit Konfigurationsversion 32 aus `config.toml` verschwunden. Beim Upgrade speichert Octomind die entfernten
Tabellen unverändert nach `besydr-carry/supervisor.toml` im Ordner mit `config.toml`. Besydr liest die Datei einmal beim ersten Lauf und übernimmt die
passenden Einstellungen in seine eigene Konfigurationsdatei.

Früher von Octomind gelernte Lehren importiert Besydr beim ersten Lauf. Sie liegen ab dann im Datenverzeichnis von Besydr.

## Siehe auch

- [Supervisor](14-supervisor.de.md)
- [Skills](15-skills.de.md)
- [Guardrails](18-guardrails.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
