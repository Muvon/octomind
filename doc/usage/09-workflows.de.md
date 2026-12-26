# Workflows: Agenten-Workflows mit mehreren Agenten und Schritten

Mit KI-Agenten-Workflows führst du wiederholbare mehrstufige Aufgaben aus lokalen TOML-Dateien oder installierten Taps direkt im Terminal aus.
Die Anleitung behandelt sequenzielle, parallele, Schleifen-, bedingte und Graph-Ausführung für die CLI-Automatisierung.

## Loslegen

Speichere dies als `myflow.toml`. `assistant` ist der Standard-Agent und kommt mit dem eingebauten Tap:

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

Echte Läufe zeigen Fortschritt und Antworten auf stderr. Für strukturiertes stdout nutze `--format jsonl`; ohne es bleibt stdout leer. `--dry-run`
gibt einen Plan aus, ohne stdin zu lesen oder Schritte zu starten.

Zur Vorverarbeitung der Eingabe in einer Sitzung siehe [Guardrails](18-guardrails.de.md#guardrail-pipe-eingabeumformung-vor-dem-modell).

## Konzept

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

Eine Workflow-Datei ist ein portables TOML-Dokument. In der Hauptkonfiguration trägst du dafür nichts ein. Ihre Rollen und
nötigen Tools müssen bereits auflösbar sein. Jeder Schritt ruft `octomind run --format jsonl` auf, streamt das JSONL-Ereignislog, sammelt
Assistant-Text und Kosten- bzw. Token-Summen und gibt die erfasste Ausgabe an den nächsten Schritt.

## Einen Workflow wählen

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- Die gewählte lokale Datei oder der geholte Tap-Workflow wird als TOML geparst und geprüft, bevor stdin gelesen wird. `--dry-run` liest also nie
  stdin. Tap-Workflows sind zusätzlich auf öffentliche Tap-Rollen beschränkt, lokale Dateien nicht.
- Für einen echten Lauf ist stdin erforderlich (nicht für `--dry-run`). Terminal-stdin (nichts gepipt) und leeres gepiptes stdin (nach dem Trimmen
  leer) scheitern mit demselben Fehler: `workflow requires input via stdin`.
- stderr bekommt die Assistant-Nachricht jedes Schritts (als Markdown, wenn `enable_markdown_rendering` an ist), Fortschrittszeilen, Statistik je
  Schritt, Warnungen und die Endsumme — die Ansicht für Menschen. **stdout ist standardmäßig leer**; übergib `--format jsonl` für ein
  maschinenlesbares Ergebnis auf stdout (`assistant`-Ereignisse je Schritt und ein abschließendes `cost` — siehe
  [Maschinenlesbare Ausgabe](#maschinenlesbare-ausgabe-das-jsonl-format)) oder `--dry-run` zum Ausgeben des Plans.

## Dateiformat

Speichere das folgende vollständige Beispiel als `my-workflow.toml`. Die `role` eines Schritts ist ein Agentenname; die Beispiele nutzen
`developer`, du kannst auch einen lokalen `[[roles]]`-Namen einsetzen. Ein Schritt, der ein Spezialgebiet braucht, listet die vorzuladenden Skills,
etwa `skills = ["spec-authoring"]`. Die gezeigten Modellnamen sind ausdrückliche Überschreibungen, keine ausgelieferten Standards; sie müssen über
deinen Anbieter verfügbar sein.

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

Führe die Datei nach dem Speichern aus:

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## Graph-Routing

Geordnete Workflows bleiben der Standard. Um dieselben Schrittarten als begrenzten Kontrollfluss-Graphen zu verbinden, deklariere `entry`,
`max_transitions` und geordnete `[[edges]]`:

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

Kanten eines Knotens werden in Deklarationsreihenfolge geprüft. Eine bedingte Kante prüft die Ausgabe des gerade fertigen Knotens, sofern
`when.output` keine andere verfügbare Ausgabe nennt. Jeder Knoten braucht genau eine unbedingte Kante, die zuletzt deklariert wird; `$end` ist das reservierte
Endziel. Zyklen sind erlaubt, `max_transitions` begrenzt die Knotenausführungen strikt.

Alle vorhandenen Schrittarten sind Graph-Knoten, Komposition braucht also keine rekursive Syntax: ein paralleler Block kann in eine Schleife, einen
bedingten Block, einen anderen parallelen Block oder zu einem früheren Knoten führen. Fehlen `entry` und `[[edges]]`, bleibt das Verhalten nach
Deklarationsreihenfolge unverändert. Ein lauffertiger Zyklus aus parallelem Review und Fix liegt unter
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml).

## Variablenersetzung

Jeder Schritt-Prompt wird in **drei Durchläufen** aufgelöst:

**Durchlauf 1 — Workflow-Variablen.** Überall in einem Prompt wird `{{name}}` ersetzt durch:

| Variable           | Wert                                                                   |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | Der rohe stdin-Inhalt (getrimmt)                                       |
| `{{step_name}}`    | Die volle Textausgabe eines früher abgeschlossenen Schritts (per Name) |
| `{{parallel_step}}`| Name eines parallelen **Blocks** → Ausgaben aller Unterschritte aneinandergehängt; Name eines expandierten Unterschritts → Ausgaben aller Repliken aneinandergehängt (siehe [Parallel](#modus-parallel-true-aktiviert-nebenläufigkeit)). In einem **dynamischen parallelen Block** (mit `match`) ist der Blockname die Schleifenvariable je Element im Template und wird nach dem Fan-out zur zusammengefügten Blockausgabe (siehe [Dynamischer Fan-out](#dynamischer-fan-out-match)). |

Ein unbekanntes `{{var}}` bleibt in diesem Durchlauf **unberührt**, damit der nächste es als eingebaut beanspruchen kann.

**Durchlauf 2 — eingebaute Platzhalter.** Dann werden diese eingebauten Platzhalter erweitert, wie im Chat (ohne Anführungszeichen, direkt so im Prompt):

| Platzhalter      | Wird zu                                                 |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | Aktuelles Datum/Uhrzeit                                 |
| `{{CWD}}`        | Arbeitsverzeichnis des Projekts                         |
| `{{SHELL}}`      | Erkannte Shell                                          |
| `{{OS}}`         | Betriebssystem                                          |
| `{{BINARIES}}`   | Verfügbare Entwicklerprogramme im PATH                  |
| `{{ROLE}}`       | Der aufgelöste Rollenname                               |
| `{{SYSTEM}}`     | Zusammenfassung der Systeminformationen                 |
| `{{CONTEXT}}`    | Projektkontext-Paket                                    |
| `{{GIT_STATUS}}` | `git status` des Arbeitsverzeichnisses                  |
| `{{GIT_TREE}}`   | Dateibaum der von Git verfolgten Dateien                |
| `{{README}}`     | Inhalt der Projekt-README                               |

> Die Prüfungen vor dem ersten Schritt akzeptieren die eingebauten Platzhalter oben. Ein `{{var}}`, das weder `{{input}}` noch ein
> deklarierter Schrittname noch einer dieser eingebauten ist, wird vor jedem Schritt als *unbekannte Variable* abgelehnt.

**Durchlauf 3 — Kontextdateien einbetten.** Jeder Block `<context>path</context>` oder `<context>path:start:end</context>` wird durch den Inhalt der
Datei als XML ersetzt (wie im Chat). Mit `path:start:end` bettest du nur einen Zeilenbereich ein. Weil das bei jedem
Schritt-Prompt läuft, kann ein Schritt auch in *seiner eigenen* Antwort einen Block `<context>src/main.rs</context>` ausgeben, und der nächste
Schritt, der `{{that_step}}` interpoliert, bekommt die Datei eingebettet.

In geordneten Workflows werden Vorwärtsverweise (`{{later}}` in einem früheren Schritt) vor der Ausführung abgelehnt. Graph-Workflows erlauben
deklarierte Ausgaben in beliebiger Dateireihenfolge, scheitern aber zur Laufzeit, wenn die gewählte Route sie nicht erzeugt hat. Schrittnamen müssen
in der ganzen Datei eindeutig sein, auch Unterschritte. `<context>`-Blöcke nutzen spitze Klammern statt `{{ }}` und gelten nicht als
Variablenverweise.

Füge zum Beispiel nach `spec` diesen sequenziellen Schritt ein, um seine Ausgabe und eine Quelldatei einzubeziehen:

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## Schrittarten

### Sequenziell (Standard)

Führt `octomind run` einmal mit dem aufgelösten Prompt aus. Kein Flag nötig — jede Tabelle `[[steps]]` ohne
`parallel`/`loop`/`conditional = true` ist sequenziell.

Optionale Felder jedes sequenziellen Schritts (auch Unterschritte in parallelen, Schleifen- und bedingten Blöcken):

| Feld | Standard | Beschreibung |
|-------|---------|-------------|
| `session` | `"fresh"` | Richtlinie zur Sitzungswiederverwendung (siehe [Sitzungsmodi](#sitzungsmodi)) |
| `timeout` | `0` | Sekunden, bevor der Unterprozess beendet wird; 0 = kein Timeout |
| `retries` | `0` | Zusätzliche Versuche bei Exit ungleich null oder leerer Ausgabe |
| `model` | _(Rollenstandard)_ | Hauptzweck-Modell des Schritts überschreiben; Format `provider:model` (z. B. `anthropic:claude-sonnet-4-6`). Als `--model` an den Unterprozess. Darf nicht leer sein, wenn angegeben. |
| `workdir` | _(cwd des Orchestrators)_ | Arbeitsverzeichnis des Kindes; relative Pfade gegen das cwd des Orchestrators. Muss zur Ausführung existieren und ein Verzeichnis sein. |
| `skills` | _(geerbte Umgebung)_ | Skill-Namen, die der Unterprozess vor seinem ersten Zug erzwungen lädt. Als `OCTOMIND_SKILLS` (kommagetrennt) weitergegeben — derselbe Mechanismus wie in interaktiven Sitzungen. Ein Skill, der nicht geladen werden kann, lässt den Schritt mit `Skill <name> not found` scheitern. |
| `capabilities` | _(geerbte Umgebung)_ | Exakte Namen installierter Fähigkeiten, die vor dem ersten Zug geladen werden. Als `OCTOMIND_CAPABILITIES` (kommagetrennt); keine Aliase, kein unscharfes Matching. |
| `readonly` | `false` | Den Agenten des Schritts mit `--readonly` starten: nur Tools mit wahrer MCP-Annotation `readOnlyHint` werden angeboten und laufen, er hat also keine Shell und kann nicht delegieren. Muss `true` oder `false` sein. |

### Modus `parallel`: true aktiviert Nebenläufigkeit

Unterschritte laufen gleichzeitig und werden wieder zusammengeführt, bevor der Block endet. Der nächste Schritt oberster Ebene startet erst, wenn alle fertig
sind. Unterschritte können sich nicht gegenseitig referenzieren, nur den äußeren Gültigkeitsbereich.

Ein Feld `session = "continue"` an einem parallelen Unterschritt wird **still ignoriert** — parallele Unterschritte laufen immer mit frischer
Sitzung. Die Wiederverwendung gilt für sequenzielle Ausführung, auch Schleifendurchläufe und wiederholte Graph-Besuche.

**Blockfelder** (an der Tabelle `[[steps]]` mit `parallel = true`):

| Feld | Standard | Beschreibung |
|-------|---------|-------------|
| `min_success` | _(alle)_ | Mindestzahl Repliken (über den ganzen Block, nach `count`-Expansion), die gelingen müssen, damit der Block besteht. So verträgt ein Fan-out einen wackligen Zweig. Außerhalb des Bereichs → Fehler in der Vorprüfung. |
| `max_parallel` | _(unbegrenzt)_ | Deckel für gleichzeitige Repliken (per Semaphore). Ohne Angabe starten alle zugleich. Muss ≥ 1 sein. |

**Verschiedene Modelle / Prompts** sind einfach benannte Unterschritte — jeder mit eigenem `model` und `prompt`. Ein besonderes Feld für
„Modell-Sweeps“ gibt es nicht; kopiere einen Block `[[steps.run]]` je Zweig (Namen sind eindeutig, jeder Zweig also referenzierbar). Das einzige
Fan-out-Feld ist `count`, um einen identischen Unterschritt zu wiederholen:

| Feld | Standard | Beschreibung |
|-------|---------|-------------|
| `count` | _(1)_ | Diesen Unterschritt N-mal **unverändert** ausführen — gleiche `role`, gleiches `model`, gleicher `prompt`. Sampling kann verschiedene Ausgaben erzeugen; ein Aggregator wählt bzw. mischt dann die beste (Best-of-N-Sampling). Nur Kurzschreibweise fürs N-fache Kopieren. Muss ≥ 2 sein. **Nur** an einem parallelen Unterschritt gültig, sonst abgelehnt. |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**Aggregationsvariablen.** Nach einem parallelen Block stehen späteren Schritten zwei Arten von `{{var}}` zur Verfügung:

- `{{<sub-step-name>}}` — ein Unterschritt mit `count` ergibt **alle Replikenausgaben aneinandergehängt** unter Überschriften `── <name> #N ──`. Ein schlichter
  Unterschritt ergibt wie zuvor seine einzelne rohe Ausgabe.
- `{{<parallel-step-name>}}` — ergibt **die (aggregierte) Ausgabe jedes Unterschritts aneinandergehängt**, ein Aggregator kann also den ganzen Block
  referenzieren, statt jeden Zweig zu nennen.

Gescheiterte Repliken (im Rahmen von `min_success` geduldet) werden in beiden Zusammenfügungen ausgelassen.

### Dynamischer Fan-out (`match`)

Alles oben ist **statisch** — die Zweige stehen in der Datei. Für eine **zur Laufzeit bestimmte** Zahl von Zweigen (etwa wenn ein Planer eine Liste
ausgibt und du je Eintrag einen Zweig willst), ergänze am parallelen Block einen `match`-Regex. Er schaltet den Block auf **dynamisch**:

- `match` ist ein Regex auf die ausdrücklich genannte Ausgabe `source`. Jeder Treffer ist ein Zweig.
- Der Block hat **genau einen** Unterschritt — das Template je Element.
- Der eigene Name des Blocks ist die **Schleifenvariable**. Im Template ergibt `{{<block-name>}}` *das Element dieses Zweigs* (eine Aufgabe). Die
  Ausgabe jedes Zweigs sammelt sich unter dem **Namen des Unterschritts**, ein späterer Schritt liest mit `{{<sub-step-name>}}` also *alle Zweige
  verbunden*.
- Der Elementtext ist **Fanggruppe 1** des Regex (er muss eine definieren). Getrimmt; leere Treffer fallen weg.
- Die Zahl der Zweige ist bis zur Laufzeit unbekannt. `max_parallel` begrenzt die Nebenläufigkeit; `max_cost` gilt auch, während Zweige laufen
  (siehe Kostenbudget); `min_success` ist eine absolute Zahl.

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` lässt einen Aufgabentext über Zeilen gehen; `(.*?)` ist nicht gierig, jedes `<task>…</task>` also ein eigenes Element. Die beiden Namen
spielen beim Fan-out verschiedene Rollen: `{{research}}` (der Block) ist die Schleifenvariable — eine Aufgabe je Zweig —, während `{{researcher}}`
(der Unterschritt) die Ausgaben aller Zweige sammelt. Nach dem Block enthalten sowohl `{{researcher}}` als auch die eigene Ausgabe des Blocks
`{{research}}` das zusammengefügte Ergebnis. Eine lauffertige Kopie liegt unter
[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml).

### Schleife (`loop = true`)

Unterschritte laufen innerhalb jeder Iteration nacheinander. Zwischen Iterationen wird `exit_when` gegen die Ausgabe des genannten Schritts geprüft:

- `exit_when = { output = "tester", contains = "NO ISSUES" }` — Teilstringtreffer
- `exit_when = { output = "tester", matches = "^PASS" }` — Regex-Treffer (Rust)
- ohne `output` wird die Ausgabe des letzten Schritts geprüft

Wird `max_iterations` ohne Ausstieg erreicht, endet die Schleife mit den Ausgaben der letzten Iteration und einer Warnung auf stderr (der Workflow
scheitert **nicht**).

### Bedingt (`conditional = true`)

`condition` prüft die Ausgabe eines früheren Schritts (gleiche Form wie `exit_when`). Bei Treffer laufen die Namen in `on_match`, sonst
`on_no_match`. Übersprungene Unterschrittnamen ergeben später leere Strings.

Ohne `output` in der `condition` wird der zuletzt abgeschlossene Schritt geprüft. Ist noch **keiner** abgeschlossen (die Bedingung ist der erste
Schritt), scheitert der Workflow mit `conditional step '<name>': no prior step output to test`.

## Sitzungsmodi

| Modus                         | Verhalten                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"` (Standard) | Neue Sitzung je Aufruf; frühere Historie wird nicht wiederverwendet. Sitzungsdateien und Tool-Nebenwirkungen können bleiben. |
| `session = "continue"`        | Erster Lauf: neue Sitzung, die ID wird gemerkt. Spätere Läufe (Schleifeniteration 2+ oder eine Wiederholung) nach einem erfolgreichen Lauf nutzen dieselbe Sitzung, nachdem versucht wurde, ihr `/done` zu senden. Eine Wiederholung vor jedem erfolgreichen Lauf startet eine neue Sitzung. Die automatische Wiederverwendung ist auf diesen Workflow-Aufruf begrenzt. |

**Prompt-Regel bei continue:** beim *ersten* Lauf wird der Template-Prompt gesendet. Nach einem erfolgreichen Aufruf wird er bei späteren Läufen
**durch** die neueste rohe Ausgabe des vorigen Schritts **ersetzt** — die Sitzung hält schon den vollen Kontext und braucht nur das neueste Signal.
So läuft eine Generator/Tester-Schleife, ohne in jeder Iteration die ganze Spezifikation neu zu senden.

Jeder Schritt hat seine eigene Sitzungs-ID. In einer Schleife sammeln `developer` und `tester` getrennte Verläufe. Der erzeugte Sitzungsname hat
die Form `wf-<sanitized-workflow-name>-<step-name>-runN` (Workflow- und Schrittnamen auf ASCII-Alphanumerik und `-` bereinigt; N wird im
gemeinsamen Sitzungsverzeichnis reserviert). Der Workflow merkt sich die Namen nur für diesen Aufruf und nutzt sie später nicht wieder. Das löscht
keine gespeicherten Sitzungsdateien und macht Dateisystemänderungen nicht rückgängig.

## Kostenbudget (`max_cost`)

`max_cost` ist eine harte Grenze in USD für die Ausgaben eines Workflow-Laufs. Sobald die Kosten des Laufs sie erreichen, sendet kein Schritt
mehr eine Modellanfrage. Das gilt für sequenzielle und parallele Schritte, Wiederholungen, Schleifen und alles, was ein Schritt startet, etwa
delegierte Agenten, die Verdichtung des Verlaufs und verschachtelte Workflows. Eine bereits laufende Anfrage wird zu Ende geführt, der Lauf kann
die Grenze also um höchstens eine Anfrage je gerade laufendem Prozess überschreiten.

Setze einen positiven USD-Betrag vor jede Tabelle `[[steps]]`, zum Beispiel:

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

Ohne `max_cost` hat der Workflow keine Grenze. `--dry-run` zeigt den eingestellten Betrag.

Ein gestoppter Lauf endet mit einem Exit ungleich null. Ein an der Grenze gestoppter Schritt wird nicht wiederholt. Ein Lauf, dessen letzte
Anfrage genau auf der Grenze landet, endet normal.

Eine Anfrage an ein Modell ohne bekannten Preis zählt als `0` und bringt den Lauf der Grenze also nicht näher. Der Bericht des Laufs
trägt dann `unpriced: true`.

Um die Ausgaben über Prozesse hinweg zu zählen, führt der Workflow ein Kassenbuch: eine private Datei in einem temporären Verzeichnis, das am
Ende des Laufs gelöscht wird. Jeder Schrittprozess fügt pro Modellantwort eine Zeile an. Kosten, die ein Plugin meldet, zählen mit, die eigenen
Anfragen des Plugins stoppt die Grenze aber nicht. Die Variablen, die das Kassenbuch an Schritte weitergeben, stehen unter
[Umgebungsvariablen](../reference/04-environment-variables.de.md), die Felder für Sitzungsausgaben in der
[Konfigurationsreferenz](../reference/03-config-reference.de.md).

## Wiederholungen und Timeouts

- `retries = N` — bis zu N zusätzliche Versuche bei Fehlschlag (Standard 0 ≙ ein Versuch).
- Ein Schritt „scheitert“, wenn der Unterprozess mit Exit ungleich null endet **oder** keine Assistant-Ausgabe erzeugt.
- `timeout = S` — Sekunden, bevor der Unterprozess beendet wird (Standard 0 ≙ kein Timeout). Ein Timeout zählt als Fehlschlag.
- Sind alle Wiederholungen verbraucht, endet der Workflow mit `step '<name>' failed after <N> attempts: <reason>`, wobei `<reason>` der Fehler des
  letzten Versuchs ist — etwa `failed exit code Some(1) (attempt N/N)`, `timed out after Ss (attempt N/N)`,
  `produced no assistant output (attempt N/N)` oder ein Startfehler, der das Programm nennt.

Um jeden Versuch zu begrenzen, setze diese Felder an einem sequenziellen Schritt vor der nächsten Tabelle (vorhandene Werte ersetzen):

```toml
timeout = 300
retries = 1
workdir = "."
```

Platzhalter und `<context>`-Erweiterung laufen im Orchestrator, bevor das Kind startet; `workdir` ändert das Verzeichnis des Kindprozesses, nicht
das Basisverzeichnis der ersten Erweiterung.

## Durchgängiges Beispiel

Speichere diese Generator-Tester-Schleife als `gan.toml`; sie baut, prüft und bewertet:

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

Führe sie aus:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### Fan-out → Aggregat (über Modelle)

Speichere dies als `fanout.toml`, um dieselbe Aufgabe parallel auf drei Modellen zu fahren, einen Fehlschlag zu dulden und dann einen Aggregator die
beste Antwort wählen und zusammenfassen zu lassen. Jeder Zweig ist ein schlichter benannter Unterschritt mit eigenem `model`. Eine lauffertige Kopie
liegt unter [`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml).

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}` (der Blockname) wird zu allen drei Zweigausgaben, aneinandergehängt unter den Überschriften `── opus ──`, `── gpt ──`, `── gemini ──`; oder referenziere
jeden Zweig als `{{opus}}` / `{{gpt}}` / `{{gemini}}`. Führe ihn aus:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## Fortschrittsausgabe (stderr)

Aller Fortschritt geht auf **stderr**. Die Darstellung hängt davon ab, ob stderr ein Terminal ist:

- **Interaktiv (stderr ist ein TTY):** jeder Schritt öffnet einen Kasten `╭ <name>`, und während er läuft, zeigt ein Spinner das neueste
  Stream-Ereignis plus eine gedimmte laufende Summe (verstrichen · Kosten · ⚒Tools). Am Ende verschwindet der Spinner, und der Kasten schließt mit
  `╰ ✓ <name>  …stats`.
- **Gepipt / umgeleitet:** kein Spinner — Ereignisse werden beim Eintreffen hinter einer Schiene `│ ` ausgegeben. Du siehst
  `ToolUse` (`▸ tool · server` plus Parameter), `Skill`, `Status`, `McpNotification`, `Retry` und `Error`. Assistant-Text, Denken
  und Kostenereignisse erscheinen dort nicht; gescheiterte Tool-Aufrufe zeigt die Zahl `⚒N ✗F` in Schritt- und Gesamtstatistik.

Ein gekürzter Lauf sieht mit Farbe und ohne Abrechnungsspalte so aus:

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- Parallele Unterschritte zeigen keine Live-Ereignisse; jeder gibt eine Ergebniszeile aus, wenn der Block fertig ist.
- Der Kopf ist `workflow · <name>`; die tatsächliche Fußzeile enthält Dauer, Gesamtabrechnung, Token und Toolzahlen.
- In einer Schleife trägt der Kastentitel das Suffix `[i/max] <loop-name>`.
- Ein gescheiterter Versuch schließt mit `╰ ✗ <name>  <reason>` statt `╰ ✓ …`.
- Das Zeichen `⚒N` ist die Zahl der Tool-Aufrufe; bei Fehlschlägen wird daraus `⚒N ✗F` (F = gescheiterte Aufrufe).

**Woher die Zahlen kommen.** Die Statistik stammt aus dem JSONL-Strom von `octomind run --format jsonl`: Kosten, Token-Summen und Tool-Verfolgung je
Ereignis. `cost`, `input_tokens` und `output_tokens` je Schritt kommen aus der Nutzlast des `cost`-Ereignisses, und die **gezeigte Token-Summe
ist `session_tokens`** (die sitzungsweite Summe des Laufs), *nicht* `input + output`. Toolzahlen werden live gezählt: `⚒N` steigt bei jedem
`ToolUse`, `✗F` bei jedem gescheiterten `ToolResult`. Die Dauer ist die Wanduhrzeit des Unterprozesses. Die Fußzeile summiert Dauer, Kosten,
Token und Toolzahlen über alle Schritte.

> **Continue-Schritte melden Differenzen je Aufruf.** Der Unterprozess eines Schritts mit `session = "continue"` meldet bei jedem Fortsetzen *kumulierte* Sitzungskosten und -Token (jede Schleifeniteration oder Wiederholung). Octomind zieht ab, was die Sitzung des Schritts schon gemeldet hatte, sodass Schrittzeile und Fußzeilensumme schon gemeldete Ausgaben nicht erneut zählen — ohne dies würde eine Verfeinerungsschleife mit N Iterationen die Kosten etwa N-fach (sich aufschaukelnd) überzählen. Frische und parallele Schritte sind je Aufruf eine neue Sitzung und werden wie sie sind gemeldet.

## Maschinenlesbare Ausgabe: das JSONL-Format

Ein schlichter Lauf schreibt nichts auf stdout — er ist zum Ansehen auf stderr gedacht. Um das Ergebnis programmatisch zu nutzen, übergib
`--format jsonl`:

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

stdout trägt dann zeilengetrenntes JSON:

- Sequenzielle Schritte geben beim Abschluss ein `assistant`-Ereignis aus: `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`.
  Bei einem sequenziellen letzten Schritt ist es das Endergebnis. Endet die Ausführung auf einem parallelen Block, enthält das letzte Ereignis nur
  die letzte Unterschritt-Ausgabe; füge einen sequenziellen Aggregator für ein zusammengefügtes Ergebnis hinzu. Nach dem Zusammenführen aller Zweige wird
  je Unterschritt ein Ereignis (mit dessen Namen als Schlüssel) mit dessen gesammelter Ausgabe ausgegeben; Blockaggregat und Schleifenvariable eines
  dynamischen `match`-Blocks nicht.
- Bei erfolgreichem Abschluss ein nachfolgendes `cost`-Ereignis mit den Gesamtsummen (`session_tokens`, `session_cost` und die Aufschlüsselung der
  Input-, Output-, Cache- und Reasoning-Token). Seine `session_id` ist leer — ein Workflow hat keine einzelne fortsetzbare Sitzung.
- `workflow_report`-Ereignisse tragen dieselben Summen und je Schritt, der ein Modell ausführt, einen Eintrag in Dateireihenfolge:
  `{"name", "cost", "tokens", "result"}`. Eines erscheint, wenn ein Schritt beginnt oder endet, alle 5 Sekunden, solange die Ausgaben
  wachsen, und einmal am Ende, gleich wie der Lauf endete. Das letzte nennt auch den Grund (`end_reason`: `finished`, `failed`,
  `cost_limit` oder `canceled`). `result` ist `pending`, `running`, `ok`, `failed`, `canceled`, `cost_limit` oder `skipped`. Ein mehrfach
  ausgeführter Schritt wird aufsummiert, fehlgeschlagene Versuche eingeschlossen. Kosten sind immer eine Zahl: Eine Anfrage ohne bekannten
  Preis zählt als `0`, und Ereignis und Schritt tragen dann `unpriced: true`.

Bei SIGTERM oder SIGINT stoppt der Workflow seine Schritte, gibt das `workflow_report`-Ereignis aus und endet dann mit diesem Signal. Eine Anfrage, die beim
Stoppen ihres Schritts noch lief, wird nicht gezählt. Ein Workflow, der vor dem Start scheitert, etwa an einer ungültigen Datei, gibt kein
Ereignis aus.

Der Fortschritt je Schritt geht in beiden Modi weiter auf stderr. Bei einer echten Ausführung erzeugt nur `jsonl` Ergebnisereignisse auf stdout.
`--format` akzeptiert nur `plain` (Standard) und `jsonl`.

## Aus einer Sitzung heraus ausführen

Du kannst einen Tap-Workflow auf zwei Wegen aus einer Sitzung starten. Beide führen `octomind workflow <name> --format jsonl` mit
deiner Eingabe auf stdin und der Umgebung der Sitzung aus und liefern den `assistant`-Text des letzten Schritts.

- `/workflow` listet installierte Tap-Workflows, `/workflow <name>` zeigt die Definition eines Workflows. `/workflow <name> <input…>`
  führt ihn aus, und der Befehl kehrt erst zurück, wenn er fertig ist. Alles nach dem Namen ist wörtlich die Eingabe.
- Das Tool `tap`: `tap(action="workflow", name="<name>", input="…")` führt ihn als Hintergrund-Tap-Lauf aus und fügt das Ergebnis wie eine
  Agentenantwort in die Sitzungs-Inbox ein; `tap(action="workflow")` ohne Name listet sie; `tap(action="stop", session=<id>)` beendet einen
  laufenden. Siehe [MCP-Tools](07-mcp-tools.de.md#tool-tap-agenten-aus-taps-ausführen).

Per Name lösen hier nur Tap-Workflows auf — lokale TOML-Pfade sind eine reine CLI-Funktion.

## Den Ausführungsplan prüfen

`octomind workflow myflow.toml --dry-run` prüft die Datei, löst den Ausführungsgraphen auf und gibt den Plan auf **stdout** aus. (Dieser Plan ist das
einzige stdout eines *Standard*-Laufs; `--format jsonl` streamt zusätzlich `assistant`- und `cost`-Ereignisse — siehe oben.) Es startet keine
`octomind run`-Prozesse und liest nie stdin (die Prüfung läuft vor dem stdin-Schritt, und `--dry-run` kehrt direkt danach zurück). Damit prüfst du
einen Workflow, bevor du Token bezahlst.

```bash
octomind workflow myflow.toml --dry-run
```

## Empfohlenes Vorgehen

1. **Halte Prompts fokussiert.** Jeder Schritt ist seine eigene Sitzung — stopfe keine mehrstufige Aufgabe in einen Schritt.
2. **Nutze `session = "continue"` für Verfeinerungsschleifen.** Dass der Prompt durch die Ausgabe des vorigen Schritts ersetzt
   wird, macht eine Generator/Tester-Schleife erst möglich.
3. **Setze `max_iterations`**, um Iterationen zu begrenzen; nutze `max_cost` und Timeouts je Schritt als weitere Kontrollen.
4. **Setze `timeout`**, wenn ein Schritt an einer externen Abhängigkeit hängen kann.
5. **`--dry-run` vor jeder Änderung**, um unaufgelöste Variablen und Tippfehler zu fangen.
6. **Wähle Schrittmodelle bewusst** und setze `model` nur, wo ein Schritt seine aufgelöste Rolle überschreiben soll.
7. **Beobachte die Summen.** Kostet ein Workflow mehr als erwartet, zeigt die Statistik je Schritt auf stderr,
   an welchem Schritt es liegt.
8. **Halte Graph-Knoten auf oberster Ebene.** Verbinde vorhandene parallele, Schleifen- und bedingte Blöcke mit Kanten, statt Syntax tief zu
   verschachteln.

## Außerhalb des Umfangs

Absichtlich nicht unterstützt (nutze Shell-Komposition oder rufe `octomind run` direkt auf):

- CLI-Variableneinfügung `--var key=value` (stdin ist die einzige Eingabe)
- Workflow-Definitionen in `default.toml` (nur externe Datei)
- Automatische Wiederverwendung von Workflow-Sitzungsnamen über Aufrufe hinweg
- Ein eigenes Workflow-Artefaktfeld (ein Schritt kann trotzdem mit seinen Tools Dateien schreiben)

## Häufige Fragen

**Warum ist stdout leer?** Nutze `--format jsonl`. Um beide Kanäle getrennt zu erfassen:

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**Warum scheitert eine Variable in einem Graphen?** Der Erzeuger muss auf der gewählten Route vor dem Verbraucher laufen. Die Dateireihenfolge allein
belegt im Graph-Modus keine Verfügbarkeit.

**Warum stoppte die Schleife ohne Erfolg?** Das Erreichen von `max_iterations` gibt eine Warnung aus und behält die neuesten Ausgaben. Mache die
Ausstiegsmarke im Prompt des Bewerters ausdrücklich und prüfe sein Urteil.

**Warum bestand der Probelauf, die Ausführung aber scheiterte?** Der Probelauf prüft die Struktur; er führt keine Rollen aus, prüft keine
Zugangsdaten und nicht, ob das `workdir` eines Schritts existiert. Er holt gegebenenfalls einen benannten Tap-Workflow zum Auflösen.

## Prüfung

Vorprüfungen (jede bricht hart ab, bevor ein Schritt läuft):

- Datei existiert, gültiges TOML.
- Schrittnamen in der ganzen Datei eindeutig.
- `'input'` ist reserviert (ein Schritt darf nicht `input` heißen).
- Jedes `{{var}}` verweist auf `input`, einen eingebauten Platzhalter (`{{DATE}}`, `{{CWD}}`, `{{CONTEXT}}`, `{{GIT_STATUS}}`, …) oder eine
  deklarierte Ausgabe. Geordnete Workflows verlangen den Erzeuger früher in der Deklaration; Graph-Workflows scheitern zur Laufzeit, wenn die Route
  einen Verbraucher vor dem Erzeuger erreicht.
- Ein statischer `parallel`-Schritt hat mindestens 2 Unterschritte; `loop` hat ≥1 Unterschritt und `exit_when`; `conditional` hat `condition` und
  mindestens eines von `on_match` / `on_no_match`.
- Regex-Muster in `matches` kompilieren.
- `model` darf, wenn angegeben, kein leerer String sein.
- `max_cost` ist, wenn gesetzt, eine positive endliche Zahl.
- Der Graph-Modus verlangt `entry`, `max_transitions >= 1` und mindestens eine Kante. Jedes Kantenziel muss existieren oder `$end` sein; jeder Knoten
  muss erreichbar sein und genau eine letzte, unbedingte Route haben; mindestens eine Route zu `$end` muss erreichbar sein.
- `count` steht nur an parallelen Unterschritten und ist ≥ 2.
- `min_success` liegt, wenn gesetzt, zwischen 1 und der Gesamtzahl der Repliken; `max_parallel`, wenn gesetzt, ist ≥ 1.
- `max_iterations` ist ≥ 1.
- Ein paralleler Block mit `match` (dynamisch): `source` nennt eine verfügbare Ausgabe, der Regex kompiliert, er hat **genau einen** Unterschritt,
  und dessen Template nutzt kein `count`. `min_success` (wenn gesetzt) ist ≥ 1.

## Quellenverweise

- [CLI](../../src/commands/workflow.rs)
- [TOML-Felder des Workflows](../../src/workflow/schema.rs)
- [Prüfung](../../src/workflow/validate.rs)
- [Routing, Sitzungen und Abrechnung](../../src/workflow/run.rs)
- [Kindprozesse und Umgebung](../../src/workflow/proc.rs)

## Siehe auch

- [Befehle und Agenten](10-commands-and-layers.de.md)
- [Strukturierte Ausgabe](11-structured-output.de.md)
- [Guardrails](18-guardrails.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
