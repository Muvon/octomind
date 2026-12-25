# Agent-Skills: automatisch aktivierte Skills und Validatoren

Mit Skills lädst du wiederverwendbare Anweisungen und Zusatzressourcen in eine Octomind-Agentensitzung, mit Aktivierungsregeln und optionalen
Validatoren. Die Anleitung behandelt das Nutzen von Skills und das Schreiben ihrer Metadaten.

## Loslegen

Lege aus der Projektwurzel einen Projekt-Skill an und starte dann eine neue Sitzung, damit sein Pool zur automatischen Aktivierung ihn enthält:

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

Aktiviere ihn manuell oder sende eine frische Anfrage wie `Review the current changes and report concrete findings.`:

```text
/skill
/skill project-review
```

Erneutes `/skill project-review` schaltet ihn ab. `domains:` und `rules:` dieses Projekt-Skills beschränken die manuelle Aktivierung nicht. Mit einem
qualifizierten `namespace/name` lädst du Anweisungen aus dem Tap-Skill eines anderen Agenten.

## So funktionieren Skills

Ein Skill ist ein Verzeichnis mit einer Datei `SKILL.md` (Frontmatter-Metadaten und Anweisungstext). Beim Aktivieren wird der Anweisungstext in den
Sitzungskontext eingefügt und gibt der KI Fachwissen.

> Neu bei Taps? Skills werden meist über Taps verteilt. Wie du einen hinzufügst (etwa deinen lokalen mit `octomind tap myorg/my-skills ./my-skills`), bevor ein Tap-Skill verfügbar wird, steht unter [Tap-System](../integration/04-tap-system.de.md).

### Orte für Skills

Für Namen ohne Präfix findet Octomind Skills in dieser Reihenfolge, mit Entdopplung (**der erste Treffer hat Vorrang**) nach dem `name` im Frontmatter:

1. **Taps** (höchste Priorität) — `<tap>/agents/<namespace>/skills/<name>/SKILL.md` für den Namensraum der Sitzung
2. **Universelles Projektverzeichnis** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **Universelles globales Verzeichnis** — `~/.agents/skills/<name>/SKILL.md`
4. **Agent-Plugins** — Skills unter entdeckten Plugin-Wurzeln (`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **Skills, die ein Plugin registriert** — zum Beispiel Skills, die das Plugin Besydr aus früheren Sitzungen erzeugt; immer
   niedrigste Priorität

Beim Start verschiebt Octomind alle Skills, die noch in `~/.config/agents/skills/` liegen, nach `~/.agents/skills/`, lässt Skills, deren Name dort schon existiert, im
alten Ordner und protokolliert den Konflikt.

Um einem Agenten ein Spezialgebiet zu geben, füge einen Skill hinzu, keinen neuen Agenten; eine Variante ist die Ausnahme (siehe
[Skill oder Variante](../integration/04-tap-system.de.md#skill-oder-variante)). Ein Namensraum ist ein Verzeichnis `agents/<namespace>/` eines Taps. Sein
Basis-Agent hat das Tag `<namespace>`, seine Varianten `<namespace>:<variant>`; siehe [Tap-System](../integration/04-tap-system.de.md#aufbau-eines-taps).
Manuelle Listen zeigen Tap-Skills aller installierten Namensräume. Nutze einen Namen ohne Präfix für einen Skill des aktuellen Namensraums und
`namespace/name` für einen aus einem anderen. Das Laden über Namensräume fügt nur Anweisungen ein: es aktiviert keine Fähigkeiten des Skills, zeigt
keine gebündelten Ressourcen und führt seinen Validator nicht aus. Starte den besitzenden Agenten oder delegiere an ihn, wenn die Aufgabe seine Tools
braucht. Solche Ladungen werden beim Namensraumwechsel entfernt. Das alte oberste Verzeichnis `<tap>/skills/` wird nicht durchsucht; verschiebe
diese Skills unter ihren Besitzer-Namensraum und entferne `domains:`.

Ein Skill-Paket in einem der universellen Verzeichnisse funktioniert ohne Tap. Plugin-Skills unterstützen Listen und manuelles bzw.
Umgebungs-Laden, die automatische Aktivierung sucht derzeit aber nur in Taps, den universellen Verzeichnissen und den Skills, die ein Plugin
registriert.
[Skills über MCP](07-mcp-tools.de.md#skill--skills-aus-taps-verwalten) werden getrennt vom Tool `skill` entdeckt und brauchen zum Laden eine
interaktive Genehmigung. Die Namensraum-Besitzregel der Taps gilt nicht für lokale, Plugin- oder MCP-Skills.

## Konfiguration

Die ausgelieferte Vorlage enthält diesen Abschnitt `[skills]`. Jedes Feld außer `activation_advice` ist Pflicht. Ändere den
vorhandenen Abschnitt, statt deine Konfiguration durch ein Teilstück zu ersetzen:

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## Skills aktivieren

**1. Umgebungsvariable** — Skills beim Sitzungsstart vorladen:
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. Automatische Aktivierung** — deklarative `rules:` im Frontmatter passen auf Projekt- und Nachrichtenkontext (z. B. `Cargo.toml` existiert und der
Nutzer erwähnt Rust). Bei einem Tap-Skill begrenzt das Besitzerverzeichnis diese Regeln auf seinen Namensraum. Ein Projekt- oder globaler Skill
braucht einen passenden Eintrag `domains:` oder `"*"`, um in den automatischen Pool zu kommen. Die Aktivierung durch Nutzereingaben überspringt
bereits aktive Skills; der Weg über die Fähigkeitsabsicht zur Laufzeit kann Skill-Regeln ebenfalls auswerten.

**3. Manuell** — mit dem Befehl `/skill` oder dem MCP-Tool `skill`:
```text
/skill project-review
```

Nutze für das MCP-Tool `skill` der KI dieses Argumentobjekt zur manuellen Aktivierung:

```json
{"action":"use","name":"project-review"}
```

**4. Workflow-Schritt** — setze `skills = ["spec-authoring"]` an einem Schritt mit `role = "developer"`, um den Tap-Skill dieses Namensraums
vorzuladen. Ein Workflow-Schritt kann keinen Tap-Skill eines anderen Namensraums laden.

### Aufbau eines Skill-Verzeichnisses

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

Beim Aktivieren werden die unmittelbaren Dateien in `scripts/`, `references/` und `assets/` (keine tieferen) mit absoluten Pfaden in einem
Abschnitt `## Skill Resources` gelistet, der an den eingefügten Skill-Block angehängt wird, damit die KI sie bei Bedarf über `shell`/`view` öffnet.

## Format von SKILL.md

### Frontmatter

Dieses Beispiel ist für einen Skill unter dem universellen Projekt- oder globalen Verzeichnis `.agents/skills/`. Lasse `domains:` bei Tap-Skills weg.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

Octominds Parser liest genau diese Schlüssel: `name`, `description`, `compatibility`, `license`, `allowed-tools`, `capabilities`, `domains` und
`rules`. Jeder andere Schlüssel (auch `title` aus der AgentSkills-Spezifikation) wird still ignoriert. Der Skill lädt nur, wenn **`name` und
`description` vorhanden** sind; fehlt eines, wird er ganz übersprungen.

| Feld | Erforderlich | Beschreibung |
|-------|----------|-------------|
| `name` | ja | Konvention: kleingeschrieben mit Bindestrichen. Kennung des Skills. Muss für die Aktivierung per Name dem Verzeichnisnamen gleichen (`use`/`forget`/Auto-Aktivierung suchen `skills/<name>/` und prüfen den `name` im Frontmatter). Tap-Skills brauchen diese Übereinstimmung auch, um in `/skill` und der Liste von `skill` zu erscheinen. |
| `description` | ja | Was der Skill tut und wann man ihn nutzt. |
| `capabilities` | nein | Beim Aktivieren automatisch zu ladende Fähigkeiten. Leerzeichengetrennt oder `["git", "memory"]`. |
| `domains` | nein | Namensräume für die automatische Aktivierung von Projekt- bzw. globalen Skills: das Agent-Tag ohne `:<variant>`. Tap-Skills ignorieren das Feld; das Besitzerverzeichnis ist maßgeblich. |
| `allowed-tools` | nein | Leerzeichengetrennte erwartete Tool-Namen, keine Berechtigungen. Die Ergebnisse von `list`/`use` des MCP-Tools `skill` warnen bei fehlenden Tools; die Liste des Slash-Befehls zeigt die Warnung nicht. |
| `license` | nein | Lizenzname (z. B. `Apache-2.0`). |
| `compatibility` | nein | Anforderungen an die Umgebung als Freitext (in der MCP-Liste gezeigt). |
| `rules` | nein | Deklarative Aktivierungsregeln. Jede Zeile mit `- ` ist eine ODER-Gruppe; mit Leerzeichen getrennte Prüfungen in einer Zeile sind UND. Leer = keine deklarativen Treffer. |

Der Parser ist ein kleiner zeilenorientierter Frontmatter-Leser, kein allgemeiner YAML-Lader. Halte Metadaten einzeilig; nutze leerzeichengetrennte
Werte oder Inline-Arrays für `domains` und `capabilities`. Vermeide Inline-Kommentare: `domains: developer # review` ergäbe zusätzliche
Domänen-Token. Unbekannte Schlüssel werden ignoriert; Längen von Name und Beschreibung sowie Namenskonventionen werden nicht geprüft.

### Textteil

Der Text nach dem Frontmatter enthält die Anweisungen, wie im Beispiel `project-review` oben. Halte Aktionen konkret und lege längeres Material in
`references/`, das der Agent bei Bedarf liest.

## Deklarative Aktivierungsregeln

Das Feld `rules:` im Frontmatter legt fest, wann ein Skill automatisch aktiviert wird. Regeln werden im Prozess ausgewertet (ohne Skriptstart) bei jeder
frischen Nutzernachricht mit genug Absicht (siehe [Aktivierungsschranken](#aktivierungsschranken) unten).

### Logik

- Jede Zeile mit `- ` ist eine **ODER-Gruppe** — passt **eine** Gruppe, wird der Skill aktiviert.
- Mit Leerzeichen getrennte Prüfungen in einer Zeile sind **UND** — **alle** müssen passen.
- Leeres oder fehlendes `rules:` heißt keine deklarativen Treffer.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### Prüfarten

| Prüfung | Syntax | Beschreibung |
|-------|--------|-------------|
| `file` | `file(pattern)` | Datei oder Glob existiert im Arbeitsverzeichnis. Beispiel: `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | Treffer an Wortgrenzen in der Nutzernachricht, ohne Groß-/Kleinschreibung. Beispiel: `content(rust)` trifft „rust“, nicht „thrust“ |
| `grep` | `grep(pattern)` oder `grep(pattern, glob)` | Dateiinhalte im Arbeitsverzeichnis durchsuchen (beachtet .gitignore). Ein Glob mit `/` passt auf den Pfad ab Arbeitsverzeichnis, ohne auf den Dateinamen. Beispiel: `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` oder `env(VAR=val)` | Umgebungsvariable gesetzt und nicht leer bzw. gleich einem Wert. Beispiel: `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | Regex-Treffer im Inhalt der Nutzernachricht. Beispiel: `match(\brust\b)` |
| `bin` | `bin(name)` | Programm ist nach den Plattformregeln im PATH auffindbar. Beispiel: `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | Teilstringtreffer im Sitzungsnamen ohne Groß-/Kleinschreibung. Beispiel: `session(octomind)` trifft „260421-octomind-a1b2“ |
| `workdir` | `workdir(pattern)` | Teilstringtreffer im Pfad des Arbeitsverzeichnisses ohne Groß-/Kleinschreibung. Beispiel: `workdir(rust)` trifft „/home/dev/rust-project“ |
| `semantic` | `semantic(phrase)` oder `semantic(phrase, threshold)` | Kosinus-Abgleich von `phrase` gegen die Nutzernachricht mit lokalem Embedding (über `muvon/octomind-embed`). Löst bei Kosinus ≥ Schwelle aus (Standard `0.68`). Beispiel: `semantic(deploying to production)` kann Umschreibungen treffen, wenn ihr Wert die Schwelle erreicht. |

### Auswertungskontext

- **`file`**, **`grep`**, **`workdir`** — gegen das Arbeitsverzeichnis des Projekts ausgewertet.
- **`content`**, **`match`**, **`semantic`** — gegen den Nachrichtentext des Nutzers.
- **`env`** — gegen Umgebungsvariablen.
- **`bin`** — gegen den System-PATH.
- **`session`** — gegen den aktuellen Sitzungsnamen.
- Bereits aktive Skills werden übersprungen.

### Aktivierungsschranken

Die automatische Aktivierung überspringt manche Nachrichten, damit ein verirrtes Wort keine MCP-Server startet, die du nicht
brauchst:

- **Absichtsschranke** — die Nutzernachricht braucht **mindestens 8 Nicht-Leerzeichen** (nach Entfernen von XML). Kurze Bestätigungen wie `try`, `ok`, `do it` oder `fix bug` lösen nie eine automatische Aktivierung von Skill oder Fähigkeit aus.
- **Entfernen von XML-Blöcken** — Blöcke `<tag>...</tag>` (eingefügter `<skill>`-Inhalt, `<validation>`-Feedback, eingefügte Logs, System-Tags) werden vor jeder `content`/`match`/`semantic`-Auswertung aus der Nachricht entfernt, eingefügter Kontext kann also keine Fehltreffer auslösen.
- **Semantische Enthaltung bei Gleichstand** — enthält jede passende Regelgruppe eine `semantic(...)`-Prüfung, muss sie mit **0,05** Kosinus-Vorsprung vor dem nächstbesten semantischen Kandidaten des Pools gewinnen; sind zwei Skills fast gleich, wird **keiner** aktiviert. Eine passende Gruppe ohne semantische Prüfung umgeht diese Schranke; `file(...)` in einer semantischen Gruppe umgeht sie nicht. `semantic`-Prüfungen ergeben `false`, wenn das Embedding-Modell nicht bereit ist.

### Domänenbereich

Projekt- und globale Skills nutzen `domains:`, um zu begrenzen, welche Namensräume ihre Regeln auswerten:

```yaml
domains: developer devops
```

- Verglichen wird der Namensraum des Rollen-Tags: `developer` und `developer:acme` passen beide zu `domains: developer`. `domains: "*"` passt zu jedem.
- Ohne `domains:` bleibt ein Projekt- oder globaler Skill aus dem automatischen Pool, lässt sich aber manuell aktivieren oder ausdrücklich vorladen.
- Tap-Skills leiten Aktivierungs- und Vorladebereich aus `agents/<namespace>/skills/` ab. Ein Feld `domains:` in einem Tap-Skill ändert das nicht. Qualifizierte Verweise über Namensräume sind nur für manuelles Laden.

## Umgebungsvariable: OCTOMIND_SKILLS

Skills beim Sitzungsstart vorladen. Werte sind kommagetrennte exakte Skill-Namen:

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- Skills werden beim Start geladen und als per Umgebung geladen markiert; eine erfolgreiche Komprimierung per `/done` lässt ihre eingefügten Blöcke weg, die automatische Komprimierung behält aktive Skill-Blöcke
- Deklarative Regeln werden für per Umgebung geladene Skills nicht ausgewertet
- Nutze Namen ohne Präfix. Bei Tap-Skills ist nur der aktuelle Namensraum zulässig. Projekt-, globale und andere Nicht-Tap-Quellen behalten ihre übliche Rangfolge.
- Unbekannte Skill-Namen werden mit Warnung übersprungen
- Auf `OCTOMIND_SKILLS` wird keine Alias-, Teilstring-, Glob- oder semantische Suche angewendet
- Bereits aktive Skills werden nicht erneut eingefügt

## Validate-Skript

Ein optionales ausführbares Skript namens `validate` im Verzeichnis des Skills (`<tap>/agents/<namespace>/skills/<name>/validate` bei Tap-Skills) prüft
die Antwort des Assistant. Die automatische Validierung durchsucht derzeit nur Tap-Verzeichnisse: ein Validator in einem universellen Verzeichnis oder
Plugin läuft auf diesem Weg nicht, und ein manuelles Laden über Namensräume meldet keinen Validator an. Aktiviere `[skills].auto_validation`.

**Protokoll:**

- Läuft nur bei der letzten Assistant-Nachricht (Zugende)
- Unter Unix muss das Skript ausführbar sein; Windows leitet Skripte über Git Bash
- `argv[1]` = `"assistant"` (immer — das Skript bekommt die Antwort)
- `stdin` = der Inhalt der Assistant-Nachricht
- Läuft im Arbeitsverzeichnis des Projekts
- **exit 0** = Ausgabe ist gültig (setzt auch den Wiederholungszähler des Skills zurück)
- **Fehlschlag (Wiederholung und Feedback an das LLM)** verlangt **Exit ungleich null UND nicht leere erfasste Ausgabe**. Erfasst wird stderr, oder stdout, wenn stderr leer ist. Ein Exit ungleich null ohne jede Ausgabe liefert **kein Feedback** und erhöht den Zähler **nicht** — schreibe also kein stilles `exit 1` und erwarte, dass das Modell korrigiert wird.

Kopiere zum Beispiel den Skill `project-review` in den Namensraum `developer` eines lokalen Taps und füge diesen Validator hinzu. Er prüft, dass die
Antwort ihre Prüfgrenzen nennt, und gibt bei Fehlschlag umsetzbares Feedback:

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

Aktiviere die Validierung in der bestehenden Konfiguration und starte eine neue Sitzung:

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

Das Modell bekommt einen weiteren Zug zum Beheben. Die Wiederholungen begrenzt `max_retries` in `[skills]`.

## Automatisches Laden von Fähigkeiten

Deklariert ein Skill Fähigkeitsnamen aus deinen installierten Taps, zum Beispiel:

```yaml
capabilities: git memory
```

Die Aktivierung dann:

1. Löst die benannten Fähigkeiten und gewählten Anbieterdateien aus Taps auf.
2. Überspringt Fähigkeiten mit fehlenden erforderlichen Umgebungsvariablen und aktiviert den Skill-Text trotzdem.
3. Führt die Installationsskripte einer Fähigkeit aus, die einen Befehl statt eines Servers bringt, wie `capability enable`. Scheitern sie, wird
   der Skill ohne diese Fähigkeit aktiviert, und das Ergebnis sagt es.
4. Aktiviert die zugrunde liegenden Server nur mit den Tools, die jede Fähigkeit erlaubt, und merkt sich die vom Skill geladenen Server zur späteren
   Freigabe. Ein von zwei Fähigkeiten geteilter Server behält seine Tools und ergänzt die der nächsten.
5. Macht auf einem Server, den die Rolle schon betreibt, die gewährten Tools verfügbar, solange der Skill aktiv ist, auch wenn die Tool-Liste der
   Rolle sie verbirgt. Eine Rolle, deren Manifest exakte Paare `server:tool` gewährt, bekommt nichts hinzu.

Das Vergessen eines Skills verringert diese Serververweise und entfernt die auf Rollenservern gewährten Tools, außer eine andere aktive Fähigkeit oder
ein Skill gewährt sie noch. Ein geteilter Server wird deaktiviert bzw. entfernt, wenn der letzte erfasste Verweis fällt. Das ist getrennt von der
LRU des Fähigkeits-Tools im Direktmodus und durchläuft nicht dessen Domänenschranke. Plugin-Skills können auch die `mcp.json`-Server des Plugins
laden.

Für installierte Fähigkeiten `memory`/`codesearch` mit diesen Anbieterdateien überschreibe den Anbieter in der Konfiguration:

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

Zu Fähigkeits-Metadaten, semantischem Routing, Tap-qualifizierten Verweisen und `OCTOMIND_CAPABILITIES` siehe
[Token-Effizienz](16-token-efficiency.de.md).

## Befehl /skill

Skills interaktiv in einer Sitzung listen oder umschalten:

| Befehl | Wirkung |
|---------|--------|
| `/skill` | Aktive Skills zuerst, dann alphabetisch; 15 je Seite |
| `/skill 2` | Seite zwei zeigen, falls vorhanden |
| `/skill *review*` | Namen und Beschreibungen nach einem `*`-Muster filtern, ohne Groß-/Kleinschreibung |
| `/skill *review* 2` | Seite zwei der gefilterten Liste |
| `/skill project-review` | Den exakten Skill-Namen umschalten |
| `/skill developer/spec-authoring` | Die Anweisungen dieses Tap-Skills von außerhalb `developer` umschalten |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

Die Tab-Vervollständigung schlägt nach `/skill ` Namen ohne Präfix und qualifizierte Tap-Verweise vor.

### MCP-Tool `skill`

Das Tool `skill` für die KI hat drei Aktionen: `list`, `use` und `forget`. `list` nimmt optional `pattern` (Teilstringfilter auf Name und
Beschreibung), `offset` und `limit` (Standard `20`) zur Seitenblätterung. Übergib eines dieser Argumentobjekte an das Tool:

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## Checkliste fürs Schreiben

Ein Lint-Werkzeug wird nicht mitgeliefert. Prüfe beim Schreiben eines Skills von Hand:

- `SKILL.md` hat gültiges Frontmatter mit `name` und `description` (fehlt eines, fällt der Skill still weg).
- Der `name` im Frontmatter entspricht dem Verzeichnisnamen (erforderlich für `use`/`forget`/Auto-Aktivierung).
- Lieferst du ein `validate`-Skript mit, mache es ausführbar (`chmod +x`) — sonst startet es am Zugende nicht.
- Ein `validate`-Skript, das das Modell korrigieren soll, muss mit Exit ungleich null enden **und** auf stderr/stdout schreiben; ein stilles `exit 1` liefert kein Feedback.

## Häufige Fragen

**Warum hat meine Regel nichts aktiviert?** Prüfe, ob der Skill an einem unterstützten automatischen Ort liegt und sein Name zum Verzeichnis passt. Bei
einem Tap-Skill vergleiche `agents/<namespace>/skills/` mit dem Namensraum der Sitzung. Bei Projekt- oder globalen Skills muss `domains:` den
Namensraum oder `*` enthalten. Starte nach dem Hinzufügen neu und sende eine Anfrage mit mindestens acht Nicht-Leerzeichen. Mit
`/skill project-review` testest du das manuelle Laden getrennt.

**Warum lief die Validierung nicht?** Sie ist standardmäßig aus, und der Runner durchsucht nur Taps. Prüfe unter Unix das Ausführbar-Bit.
`validation_timeout = 0` bedeutet in der heutigen Implementierung eine Stunde, kein unbegrenztes Warten. Timeouts und Startfehler werden auf
Debug-Stufe protokolliert; sie erzeugen kein Reparatur-Feedback an das Modell.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**Warum fehlen Tools nach der Aktivierung?** `allowed-tools` installiert und autorisiert keine Tools. Das Laden von Fähigkeiten kann scheitern oder
bei fehlenden Umgebungsvariablen übersprungen werden, während der Skill-Text trotzdem aktiviert wird. Sieh dir das `list`/`use`-Ergebnis des Tools
`skill` und deine Fähigkeitskonfiguration an.

## Quellenverweise

| Bereich | Quelle |
|---------|--------|
| Metadaten, Entdeckung und Tool-Aktionen | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| Aktivierung, Laden per Umgebung und Validatoren | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| Slash-Befehl | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| Standards und Konfiguration | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| Komprimierungsgrenze | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## Siehe auch

- [Tap-System](../integration/04-tap-system.de.md)
- [MCP-Tools](07-mcp-tools.de.md)
- [Lernen über Sitzungen](13-learning.de.md)
- [Token-Effizienz](16-token-efficiency.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
