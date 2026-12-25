# Eigener KI-Entwicklungsworkflow

Mit dieser Anleitung baust du einen eigenen Entwicklungsworkflow, der eine Anfrage verfeinert, den Checkout untersucht und eine Korrektur umsetzt. Sie
behandelt aufeinanderfolgende Schritte und eine begrenzte Review-Schleife für alle, die lokale Workflow-TOML schreiben.

## Loslegen

Nutze die externe CLI `octomind workflow <file.toml>`, um mehrere unabhängige Aufrufe von `octomind run` zu verketten. Jeder Schritt ist eine eigene
Sitzung mit eigener Rolle, eigenem Modell und eigenen Tools. Ausgaben fließen per Ersetzung `{{step_name}}` zwischen den Schritten.

Starte eigenständige Workflow-Dateien aus der Shell mit dem Unterbefehl `workflow`. In einer Sitzung führt `/workflow <name> <input>` einen
Tap-Workflow aus. Beide Einstiege stehen unter [Workflows](../usage/09-workflows.de.md). Installiere Octomind und melde dich vor den Beispielen an:

```bash
octomind login
```

> Dieser Anwendungsfall behandelt **aufeinanderfolgende** Schritte und den Schritt **loop**. Workflows unterstützen auch **parallele** und **bedingte** Schritte sowie **Graph-Routing** (ein begrenzter Kontrollfluss-Graph `[[edges]]` mit `entry` und `max_transitions`) — siehe dazu und zur vollständigen Referenz von `retries`, `timeout`, `model` und Variablenersetzung [Workflows](../usage/09-workflows.de.md).

### Architektur

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## Den Workflow konfigurieren

Speichere dies als `dev.toml` in deinem Checkout. Sein Kontextblock liest `AGENTS.md`; ändere den Pfad auf die Anweisungsdatei deines Projekts, falls
nötig. Die Rollen-Tags werden über konfigurierte Taps aufgelöst, mit `muvon/tap` als eingebautem Fallback (beim ersten Gebrauch geklont und
danach im Hintergrund aufgefrischt). Du kannst installierte Tags oder ausdrücklich definierte lokale `[[roles]]` einsetzen. Der Ausführungsschritt zeigt eine
Modellüberschreibung auf Anthropic und verlangt `ANTHROPIC_API_KEY` samt Zugriff auf das Modell; lasse seine Zeile `model` weg, um das Modell der
aufgelösten Rolle zu nutzen.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

Die Beispiele nutzen diese optionalen Felder aufeinanderfolgender Schritte (Standards aus `src/workflow/schema.rs`, nicht aus der globalen
Konfiguration):

| Feld | Standard | Wirkung |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = nagelneue Sitzung; `"continue"` = dieselbe Sitzung über Schleifendurchläufe fortsetzen |
| `model` | _(Standard der Rolle)_ | Überschreibung `provider:model`, als `--model` weitergegeben; darf nicht leer sein, wenn gesetzt |
| `timeout` | `0` | Sekunden bis zum Beenden des Unterprozesses; `0` = kein Timeout. Ein Timeout zählt als Fehlschlag |
| `retries` | `0` | Zusätzliche Versuche bei Fehlschlag (insgesamt = `retries + 1`) |
| `workdir` | cwd des Workflows | Verzeichnis des Unterprozesses; relative Pfade zählen ab dem Workflow-Prozess, nicht ab seiner TOML-Datei |

Ein Schritt **scheitert**, wenn sein Unterprozess `octomind run` ungleich null endet, keine Assistant-Ausgabe erzeugt oder seinen `timeout` erreicht.
Sind alle Versuche verbraucht, stoppt der ganze Workflow und endet ungleich null mit `step '<name>' failed after <N> attempts: <reason>`.

## Ausführen und Ergebnisse ansehen

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

Der gesammelte Assistant-Text jedes Schritts wird nach stderr ausgegeben, neben Zeit, Kosten und Tokens. Mehrere Assistant-Ereignisse eines
Unterprozesses werden mit Zeilenumbrüchen aneinandergehängt. Die schlichte Workflow-Ausführung lässt stdout leer. Für maschinenlesbare Ausgabe:

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

Scheitert `execute`, kann `results.jsonl` trotzdem die Antwort von `research` enthalten. Mit `&&` läuft `jq` nur nach erfolgreichem Workflow. Der
Filter wählt die Antwort von `execute`.

Die JSONL-Ausgabe des Workflows gibt abgeschlossene Schrittantworten mit `step`-Namen aus, danach ein Sammelereignis `cost`. `--dry-run` prüft und
druckt einen Plan, ohne stdin zu lesen oder Sitzungen zu starten; Anbieterzugriff oder Erfolg prüft er nicht.

> **Prompts von Workflow-Schritten lösen drei Arten `{{var}}` auf:** `{{input}}` (stdin), jede frühere Ausgabe `{{step_name}}` und eingebaute Platzhalter (`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …). Die Vorabprüfung (`src/workflow/validate.rs`, auch bei `--dry-run`) weist **jedes andere** `{{var}}` vor dem Lauf ab. Du kannst auch eine Datei mit `<context>path</context>` / `<context>path:start:end</context>` einbetten. Siehe [Workflows → Variablenersetzung](../usage/09-workflows.de.md#variablenersetzung).

## Eine begrenzte Prüfschleife hinzufügen

Speichere diese Alternative als `validated-dev.toml`, um einen Zyklus aus Recherche und Test hinzuzufügen. Beide Teilschritte behalten über
`session = "continue"` eine fortlaufende Sitzung, jede Runde baut also auf der vorigen auf, statt kalt zu starten:

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

Führe sie aus mit:

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

Fortlaufende Sitzungen verhalten sich so:

- **Runde 1** führt `research` mit dem Vorlagen-Prompt aus (`Gather context for: <refined task>`), dann `tester` mit seinem.
- **Runde 2+**: für jeden fortlaufenden Schritt versucht `octomind` zuerst `/done` (nach Möglichkeit, ohne Garantie), um den bisherigen Kontext zu komprimieren, und **ersetzt dann den Vorlagen-Prompt durch die rohe Ausgabe des zuletzt gelaufenen Schritts**. In Runde 2 bekommt `research` also nicht erneut `Gather context for: …`, sondern das letzte Urteil von `tester` und reagiert darauf. Ebenso reagiert `tester` auf die frische Ausgabe von `research`. Die Sitzung enthält die ganze Aufgabe schon, jede Runde liefert ihr nur das neueste Signal.
- Nach jeder Runde wird `exit_when` geprüft. Die Schleife stoppt, sobald die Ausgabe von `tester` `READY` ist, umgebender Leerraum erlaubt. Die verankerte Regex trifft `NOT READY` nicht.

Die Wiederverwendung der Sitzungsnamen ist **auf einen einzigen Aufruf von `octomind workflow` beschränkt** — die erzeugten Namen
(`wf-<workflow>-<step>-<uuid>`) werden bei jedem Lauf neu erzeugt; ihr gespeicherter Verlauf wird nicht automatisch gelöscht. Die volle Referenz
steht unter [Workflows → Sitzungsmodi](../usage/09-workflows.de.md#sitzungsmodi).

Wird `max_iterations` ohne Treffer erreicht, warnt der Workflow und geht mit den letzten Ausgaben zu `execute` weiter. Das ist eine begrenzte
Verfeinerungsschleife, keine verpflichtende Freigabe. Nutze [bedingtes oder Graph-Routing](../usage/09-workflows.de.md#schrittarten), wenn die Umsetzung
von einem Urteil abhängen muss.

## Häufige Fragen

- **Warum ist stdout leer?** Schlichte Workflows rendern nach stderr. Nutze den JSONL-Befehl oben, um Schrittausgaben zu sammeln.
- **Warum bekam der Schritt `research` die Antwort von `tester`?** Bei Wiederverwendung bekommt ein fortlaufender Schritt statt seiner Vorlage die Ausgabe des zuletzt gelaufenen Schritts. Jeder benannte Schritt behält sein eigenes Gespräch; Schritte teilen keines.
- **Warum wiederholte ein Schritt Dateiänderungen?** Wiederholungen führen gescheiterte Schritte erneut aus; sie rollen keine Wirkungen im Dateisystem zurück. Das Beispiel erlaubt eine Wiederholung für `execute`, nutze sie also nur, wenn wiederholte Teilarbeit in Ordnung ist.
- **Warum wird eine Variable abgelehnt?** Aufeinanderfolgende Prompts dürfen `input`, abgeschlossene Ausgaben und eingebaute Platzhalter referenzieren. `--dry-run` findet nicht verfügbare Vorwärtsverweise und fehlerhafte Schleifenbedingungen vor Arbeitsbeginn.

## Modellzweck und Überschreibungen

Octomind nutzt zwei Modelle: **main**, das die Arbeit macht, und **compression**, das das Gespräch verkleinert. Workflow-Schritte sind
gewöhnliche Unterprozesse `octomind run`, das optionale `model` eines Schritts ändert also nur das Hauptmodell dieses Unterprozesses,
nicht das Komprimierungsmodell. Standardmäßig sind beide `octohub:auto`, nach `octomind login` vom Octomind-Hub bedient. Der
Workflow oben überschreibt bei einem Schritt das Hauptmodell, um zu zeigen, wie das geht.

Octomind wählt das Hauptmodell eines Workflow-Schritts in dieser Reihenfolge (das höchste gewinnt):

1. **`model = "provider:model"` je Schritt** — oben gezeigt. Es überschreibt nur den Modellnamen und behält alle anderen
   aufgelösten Parameter.
2. Das Modell, das die Definition der Rolle bzw. des Tap-Agenten deklariert (ein `[[roles]]`-Eintrag oder die Rolle im Manifest eines Tap-Agenten).
3. Ein Eintrag in `[taps]`, der dem Agent-Tag einen Modellnamen zuordnet.
4. Der Abschnitt `[model]`, den deine Konfiguration haben muss.

## Siehe auch

- [Workflow-Referenz](../usage/09-workflows.de.md)
- [CI/CD-Code-Review](01-ci-cd-code-review.de.md)
- [Delegation an mehrere Agenten](05-multi-agent-delegation.de.md)
