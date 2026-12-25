# Eine Änderung weiter korrigieren, bis sie das Review besteht

Baue eine endliche Schleife aus Umsetzung, unabhängigem Review und Korrektur, die weiterarbeitet, bis die Änderung das Review besteht.

## Das Problem

Du bittest einen Agenten um eine Änderung, entdeckst beim Review fehlende Fälle und musst Feedback in einen weiteren Prompt kopieren. Eine zweite
Korrektur kann einen neuen Fehler einführen. Du willst, dass Umsetzung, unabhängige Reviews und Korrekturdurchläufe einem ausdrücklichen Weg mit
endlichem Haltepunkt folgen.

## Was du einrichtest

- [Graph-Workflows](../usage/09-workflows.de.md) mit bedingten Kanten und `max_transitions`.
- [Getrennte Rollen](../usage/06-roles.de.md) zum Bearbeiten und Prüfen derselben Dateien.
- [Externe MCP-Tools](../usage/07-mcp-tools.de.md) von Octofs.
- [JSONL-Ausgabe](../usage/11-structured-output.de.md) zum Ansehen jedes Urteils.

## Voraussetzungen

Nutze Bash unter macOS oder Linux. Installiere Python 3 und [Octofs nach seiner eigenen Anleitung](https://github.com/Muvon/octofs#installation).
Octofs liefert Tools für Dateisystem und Shell; Octomind bringt diese nicht als eingebaute mit.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

Die Anmeldeprüfung sollte `already signed in` melden; sonst schließe den Browser-Ablauf ab. Der Workflow nutzt `octohub:auto`. Führe die Übung in
einem neuen Verzeichnis aus: die Schritte für Umsetzung und Korrektur schreiben dort ein Python-Modul.

## Schritte

### 1. Die Übung anlegen und das Programm Octofs finden

Der Befehl des Servers nutzt eine erforderliche Umgebungsvariable. Sie löst dein installiertes Programm auf, ohne einen Installationspfad anzunehmen.
Lass dieses Terminal für die übrigen Befehle offen:

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. Den Server und zwei Rollen registrieren

Speichere diesen vollständigen Konfigurationszusatz unter macOS/Linux als `~/.local/share/octomind/config/tutorial-review-loop.toml`. Überschreibst du
Daten- oder Konfigurationspfad, speichere ihn neben deine aktive Grundkonfiguration. Das Argument `mcp` ist der
[dokumentierte stdio-Einstieg von Octofs](https://github.com/Muvon/octofs#quick-start).

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. Die Verhaltensprüfungen speichern

Speichere `test_slug.py` in `review-loop-demo/`. Die Umsetzung muss ASCII-Buchstaben klein schreiben, jede Folge nicht alphanumerischer ASCII-Zeichen
durch einen Bindestrich ersetzen und führende und abschließende Bindestriche entfernen.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. Den begrenzten Graphen speichern

Speichere `review-loop.toml` in `review-loop-demo/`. Jedes Blatt nutzt eine frische Sitzung. Prüfer lesen bei jedem Besuch den aktuellen Arbeitsbaum,
eine Korrektur ist also sichtbar, ohne sich auf eine frühere Zusammenfassung zu verlassen.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. Die Wege validieren und den Tool-Zugriff ansehen

Kanten (die Wege zwischen den Schritten), die von einem Schritt ausgehen, werden in Dateireihenfolge getestet. Der erste Treffer hat Vorrang; die letzte bedingungslose Kante ist der erforderliche Fallback.
Ohne `when.output` wird der gerade fertige Knoten geprüft, hier `verdict`.

Die `(?m)^PASS\s*$` der Vorlage passt auf eine alleinstehende Zeile `PASS` irgendwo in der Antwort, auch in einer längeren Ablehnung. Sie beachtet
Groß-/Kleinschreibung und versteht den Sinn des Urteils nicht. Deshalb verbietet der Prompt des Gutachters eine Zeile `PASS` bei Ablehnung. Gibst du
sowohl `contains` als auch `matches` an, kann jeder Test die Kante wählen; sie sind nicht UND-verknüpft.

Prüfe, dass der Plan Graph-Modus, Einstieg `implement`, den bedingten Ausgang und den Fallback auf `fix` zeigt:

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

Sieh dir die aktiven Tools an. Für `tutorial-fs` sollte der Prüfer nur `view` sehen; beende dann die Ansichtssitzung:

```text
/mcp full
/exit
```

### 6. Den Zyklus aus Umsetzung und Review ausführen

Der Zähler misst Ausführungen oberster Knoten, auch wiederholte Besuche. Ein gelungener erster Durchgang kostet drei Besuche: `implement`,
`reviews`, `verdict`. Jeder Korrekturzyklus fügt drei hinzu. Die parallelen Prüfer zählen als ein Knoten, obwohl jeder eigene Modellaufrufe macht.
Erschöpfung endet mit Fehler; das ist kein bestandenes Review.

Führe aus `review-loop-demo/` aus, damit alle Kinder dieselben Dateien sehen. Die Kostenschwelle wird nach abgeschlossener Arbeit geprüft, nicht als
strikter Deckel für laufende Anfragen:

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## Prüfen, ob es funktioniert

Führe die unabhängigen Prüfungen aus. Erwarte vier bestandene Tests und `OK`; sieh dann die letzte Antwort des Gutachters an. Die exakte
`PASS`-Prüfung unten ist strenger als die mehrzeilige Regex der Vorlage.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## Varianten

- **Ein Urteil über die ganze Antwort verlangen.** Ersetze das Muster der Kante durch `\APASS\s*\z`, als TOML-Literal-String `'\APASS\s*\z'`. Die absoluten Anker der Rust-Regex verhindern, dass eine in anderen Text eingebettete Zeile `PASS` passt.
- **Einen Korrekturzyklus erlauben.** Setze `max_transitions` auf `6`: drei Knoten für den ersten Durchgang und drei für eine Korrektur. Der Workflow scheitert, wenn sein sechster Knoten noch zu einer weiteren Korrektur führt.
- **Die Prüfungen deines Repositorys nutzen.** Ändere Rolle, Anfrage und Prüfer-Prompts zusammen, auch den erlaubten Bearbeitungsumfang und den exakten Testbefehl. Halte den Dateizugriff der Prüfer von den Tools des Bearbeiters getrennt.

## Fehlersuche

**Der Server startet nicht.** Exportiere `TUTORIAL_OCTOFS_BIN` im Terminal des Workflows erneut und prüfe mit `test -x "$TUTORIAL_OCTOFS_BIN"`. Der
Platzhalter `{{ENV:TUTORIAL_OCTOFS_BIN}}` muss zu einem nicht leeren Programmpfad auflösen.

**Der Graph erreicht seine Grenze.** Lies die gespeicherten Urteile und behebe vor einem neuen Lauf das wiederkehrende Problem. Eine höhere Grenze
erlaubt mehr Arbeit, belegt aber keinen Fortschritt. Vor dem Fehlschlag geschriebene Dateien bleiben im Verzeichnis.

**Der Graph akzeptiert eine Ablehnung mit PASS.** Nutze die Regex-Variante für die ganze Antwort und sieh dir das volle Urteil an. Der Abgleich ist
textlich; er erkennt nicht, dass der umgebende Text der Zeile widerspricht.

**Der Agent sagt, Tests seien bestanden, aber deine Prüfung scheitert.** Behandle den lokalen Testbefehl als beobachtbares Ergebnis. Sieh dir
`slug.py` und die Tool-Ausgabe an; setze ein Modellurteil oder ein erfolgreiches Workflow-Ende nicht mit Testausführung gleich.

## Siehe auch

- [Workflows](../usage/09-workflows.de.md)
- [Rollen](../usage/06-roles.de.md)
- [MCP-Tools](../usage/07-mcp-tools.de.md)
- [Strukturierte Ausgabe](../usage/11-structured-output.de.md)
