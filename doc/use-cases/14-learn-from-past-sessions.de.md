# Projektkorrekturen in die nächste Sitzung mitnehmen

Speichere Projektkorrekturen als dauerhafte Lehren, die das Besydr-Plugin automatisch zu verwandter Arbeit in späteren
Octomind-Coding-Sitzungen hinzufügt. Eine neue Konfiguration führt Besydr standardmäßig auf.

## Das Problem

Du korrigierst am Montag den Ansatz eines Agenten, startest am Freitag eine neue Sitzung und bekommst denselben Fehler wieder. Das alte
Gespräch enthält die Korrektur, die neue Anfrage aber nicht. Du brauchst eine dauerhafte Aufzeichnung der Regel und eine Möglichkeit
zu sehen, ob diese Aufzeichnung das Modell tatsächlich erreicht, wenn verwandte Arbeit beginnt.

## Was du einrichtest

- [Lernen über Sitzungen](../usage/13-learning.de.md), das das Besydr-Plugin bereitstellt: Extraktion von Lehren, Speicherung und
  Abruf. Siehe [Besydrs Seite zum Lernen](https://besydr.com/docs/learning).
- [`/done` und `/learning`](../reference/02-session-commands.de.md) zur Extraktion und zum Prüfen der Einträge. `/learning`
  gibt es, solange das Plugin verbunden ist.
- Ein separates [Konfigurationsverzeichnis und eine lokale Rolle](../usage/03-configuration.de.md) für eine wiederholbare Übung.

## Voraussetzungen

Nutze eine Unix-Shell unter macOS oder Linux und Python 3.11 oder neuer. Du brauchst die installierte Binary von Octomind und deine bestehende
Anmeldung. Diese Übung verwendet `octohub:auto` und benötigt keinen externen Memory-MCP-Server.

```bash
octomind --version
octomind login
python3 --version
```

Bei einer bestehenden Anmeldung wird gemeldet, dass du bereits angemeldet bist. Lass das Terminal und die Sitzung offen, bis die Extraktion
fertig ist; `/done` plant Arbeit im Hintergrund ein und wartet nicht auf jede Gedächtnisoperation.

## Schritte

### 1. Ein Projekt mit stabiler Identität anlegen

Projektbezogene Lehren verwenden den Ordnernamen der Repository-Wurzel (außerhalb eines Repositorys den Namen des Arbeitsverzeichnisses) und
den Rollennamen. Nutze für beide Sitzungen dasselbe Verzeichnis und dieselbe Rolle.
Schreibe die Regel während dieser Übung nicht in `AGENTS.md`: Sonst würde sie schon beim Start mitgegeben und
das Abrufexperiment wäre nicht eindeutig.

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Prüfen, ob Besydr verbunden und das Lernen an ist

Octomind lernt nicht mehr selbst; das übernimmt das Besydr-Plugin. Eine neue Konfiguration führt es auf, also muss hier nichts
eingeschaltet werden. Prüfe, dass die erzeugte Konfiguration das Plugin aufführt und sein Eintrag kein `enabled = false` hat:

```bash
grep besydr .octomind-config/config.toml
```

Ist das Programm `besydr` nicht installiert, lädt Octomind es beim ersten Gebrauch herunter. Besydr liest den Octomind-Hub-Schlüssel, den
`octomind login` speichert. Lernen ist in Besydrs eigener Konfiguration standardmäßig an (`[learning] enabled = true`), ebenso
seine erzeugten Regeln (`[learning.evolution]`), die aus Lehren Skills und Guardrails machen; siehe
[Besydrs Konfiguration](https://besydr.com/docs/configuration). Setze dort `[learning.evolution] enabled = false`, damit es in
dieser Übung bei Lehren bleibt.

Speichere `.octomind-config/90-learning.toml`. Diese vollständigen Überschreibungstabellen werden mit der erzeugten Konfiguration zusammengeführt.

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Validiere und starte die erste Sitzung. Die Rolle ist lokal und oben ausdrücklich definiert; ein Entwicklungs-Tap ist nicht nötig.

```bash
octomind config --validate
octomind run memory_demo
```

### 3. Die Korrektur als dauerhafte Nutzerregel aussprechen

Sende die erste Zeile als eine Nachricht und warte auf die Antwort. Sende dann die zweite Zeile.
Die Regel nennt dieses Repository, damit der Extraktor einen Beleg für den Projektbezug hat. Kurze Lehren verlangen ein wörtliches
Zitat eines echten Nutzers und eine separate Prüfung, dass es die Regel stützt; der Rat eines Agenten selbst wird nicht zur Nutzerregel.

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. Die Aufgabe abschließen und die Extraktion prüfen

Gib nach der Antwort `/done` ein. Octomind komprimiert das Gespräch und informiert das Besydr-Plugin, bevor es irgendetwas
entfernt; Besydr beginnt dann, im Hintergrund Lehren zu extrahieren.

Führe `/learning list` erneut aus, wenn die Hintergrundarbeit fertig ist. Möglicherweise gibt es keinen neuen Eintrag: Die Extraktion verwirft
Material, das nicht belegt oder nicht wiederverwendbar ist. Deute die Rückkehr des Befehls nicht als Beweis, dass eine Lehre gespeichert wurde.

```text
/done
/learning list
```

Suche die neue Regel in der ungefilterten Liste. Das Beispiel unten prüft Zeile 1; setze die aktuelle Zeilennummer der ungefilterten Liste ein,
falls deine Regel woanders steht. `show` lädt die ungefilterte Liste neu, deshalb sind gefilterte Zeilennummern nicht verlässlich.
Achte auf den Regeltext, den Dateipfad, den Geltungsbereich, die Quellsitzung und die Belegverweise.

```text
/learning list
/learning show 1
```

### 5. Die Einträge auf der Disk finden

Verlasse die Sitzung, nachdem du die gespeicherte Regel geprüft hast. Warte zuerst, bis die Extraktion fertig ist: Besydr extrahiert auch,
wenn eine Sitzung normal endet, doch ein abruptes Schließen des Terminals kann den Client beenden, bevor er das Ende meldet.

```text
/exit
```

Unter macOS und Linux ist `~/.local/share/besydr` das Standard-Datenverzeichnis von Besydr. In dieser Übung liegen projektbezogene Lehren
unter `learning/octomind-learning-demo/memory_demo/`; globale Lehren liegen unter `learning/_/`.
`BESYDR_DATA_DIR` verschiebt das Datenverzeichnis von Besydr. `OCTOMIND_DATA_DIR` und die hier genutzte Überschreibung des Konfigurationspfads
verschieben es nicht.

Führe diesen Befehl aus, um die tatsächlichen Verzeichnisse und die Pfade der aktiven Markdown-Einträge auszugeben, ohne erzeugte Dateinamen anzunehmen:

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. Eine neue Sitzung starten und den Abruf beobachten

Starte aus demselben Verzeichnis mit demselben exportierten Konfigurationspfad. Verwende kein Flag zum Fortsetzen: Das Experiment
braucht ein neues Gespräch. Gespeicherte projektbezogene Einträge können nun für dasselbe Projekt und dieselbe Rolle abgerufen werden.

```bash
octomind run memory_demo
```

Frage nach derselben Arbeit, ohne die Regel selbst zu wiederholen. Die Antwort sollte `customer_label` beibehalten, sofern keine Umbenennung
ausdrücklich verlangt wird. Prüfe dann `/info`: Ist Besydr verbunden, zeigt es zusätzliche Zeilen dazu, was Besydr in dieser
Sitzung getan hat.

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. Gespeicherten von abgerufenem Eintrag unterscheiden

`/learning list` zeigt, was gespeichert ist. Der Abruf ist davon getrennt: Vor jeder deiner Anfragen wählt Besydr Lehren aus und fügt sie
dem Kontext des Agenten hinzu. Lehren werden nach der Ähnlichkeit ihrer Bedeutung zu deiner Anfrage geordnet. Die erste Anfrage einer Sitzung kann
zusätzlich Suchbegriffe nutzen, wenn das Embedding-Modell noch nicht geladen oder die Relevanzprüfung aus ist. Jede neue Auswahl ersetzt die vorherige.

Die Auswahl umfasst höchstens 2.000 geschätzte Token, von denen globale Lehren höchstens 512 nutzen dürfen. Lehren werden nur ganz aufgenommen,
nie abgeschnitten, sodass eine passende gespeicherte Lehre trotzdem wegen der Rangfolge oder aus Platzgründen außen vor bleiben kann.

Sieh dir die Auswahl mit einer neuen verwandten Anfrage noch einmal an:

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## Funktionsprüfung

Prüfe in der zweiten Sitzung den ungefilterten Eintrag und löse eine weitere verwandte Anfrage aus:

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

Nimm den tatsächlichen Index der ungefilterten Liste, falls er nicht 1 ist. Eine gespeicherte Regel mit Herkunftsangaben zeigt, dass das Speichern funktioniert hat. Eine Antwort, die
`customer_label` beibehält, passt zu einem Abruf, beweist ihn aber nicht: Das Modell kann ohne Hilfe zur selben Antwort kommen.
Eine Lehre, die Besydr aus Platzmangel oder wegen fehlender Relevanz weglässt, gilt als nicht bestandene Abrufprüfung, obwohl
das Speichern geklappt hat.

## Varianten

- Für eine nutzerweite Vorliebe sag ausdrücklich, dass sie projektübergreifend gilt. Der Extraktor entscheidet vorsichtig über den Geltungsbereich;
  prüfe `scope`, statt anzunehmen, dass die Regel global wurde.
- Nutze für echte Arbeit eine bestehende Entwicklungsrolle. Der Agent `developer` verwendet `developer` als seinen Ordner
  für Lehren; der Wechsel von `memory_demo` nimmt die projektbezogenen Lehren dieser Übung nicht in diesen Ordner mit.
- In längeren Sitzungen kann die Extraktion auch starten, wenn Octomind von sich aus komprimiert. Besydr extrahiert, nachdem die
  Komprimierung gelungen ist; es gibt keine Einstellung, die aus jedem Gespräch eine Lehre erzwingt.

## Fehlerbehebung

**Nach /done erscheint keine Lehre.** Lass den Prozess offen, warte auf die Extraktion und liste erneut auf. Vergewissere dich, dass der Plugin-Eintrag
`besydr` nicht deaktiviert ist, dass `[learning] enabled` in Besydrs Konfiguration auf true steht und dass das Gespräch
eine ausdrückliche, wiederverwendbare Nutzerregel enthält.
Extraktor und Prüfer dürfen einen Kandidaten zu Recht ablehnen; eine garantierte Operation „diesen Satz speichern“ gibt es nicht.

**Die Lehre existiert, aber die nächste Sitzung ignoriert sie.** Prüfe den Projektschlüssel (den Ordner, der `.git` enthält) und die
Basisrolle. Der Abruf ist durch Relevanz und Platz begrenzt; Projektfakten werden als zu prüfende Annahmen abgerufen, nicht als gesicherte
Fakten.

**Die angezeigte Zeile ist nicht der gefilterte Treffer.** Führe `/learning list` ohne Muster aus und prüfe den aktuellen Index der gewünschten
Zeile. Aktualisierungen im Hintergrund können die Reihenfolge ändern. `show` und `delete` nutzen die aktuelle ungefilterte aktive Liste.

**Ältere Einträge fehlen in der aktiven Liste.** Die Aufbewahrung kann sie in das Verzeichnis `.archive/` des jeweiligen Geltungsbereichs verschieben.
Kalte Einträge bleiben auf der Disk und werden über eine begrenzte lexikalische Suche berücksichtigt. Der ausdrückliche
Befehl `/learning clear` löscht die aktiven und kalten Einträge der aktuellen Rolle und des aktuellen Projekts; globale Einträge bleiben erhalten.

## Siehe auch

- [Lernen über Sitzungen](../usage/13-learning.de.md)
- [Besydr-Plugin](../usage/14-supervisor.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Konfiguration](../usage/03-configuration.de.md)
