# Tap-System: wiederverwendbare KI-Agenten teilen und installieren

Installiere und verfasse wiederverwendbare Octomind-Agenten, Skills, Fähigkeiten, Workflows und Plugins mit Taps, dem teilbaren
Paketsystem für Agenten. Diese Anleitung behandelt die Tap-Verwaltung, die Konfiguration von Manifesten und das Cache-Verhalten,
das du beim Entwickeln eines Taps brauchst.

## Taps verwalten

### Taps auflisten

```bash
octomind tap
```

### Einen Tap hinzufügen

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

Das lokale Verzeichnis muss schon existieren. Nutze `./` oder einen absoluten Pfad, damit sich das Symlink-Ziel richtig auflöst.

### Einen Tap entfernen

```bash
octomind untap myorg/my-agents
```

Das Entfernen eines lokalen Taps löscht seine Registrierung und den Symlink, das Quellverzeichnis bleibt. Beim Entfernen eines
GitHub-Taps bleibt sein Klon auf der Disk. Keine der Operationen leert den separaten Cache der Agenten-Manifeste.

### Einen neuen Tap anlegen

```bash
octomind tap init myorg/my-agents --agent my-agents
```

Erzeugt aus dem Gerüst des Standard-Taps (`scaffolds/tap/` im lokal heruntergeladenen eingebauten Tap) einen gebrauchsfertigen Tap.
In einem Befehl:

1. Rendert das Gerüst nach `./octomind-my-agents/` (überschreibbar mit `--dir`) und ersetzt `__TOKEN__`-Platzhalter (etwa
  `__AGENT_NAME__`, den Namen des Start-Agenten) in Dateipfaden und Inhalten. Das Rendern scheitert, wenn ein Token unaufgelöst
  bleibt, und verweigert ein nicht leeres Ziel.

2. Führt den optionalen Befehl aus `[post_create] validate` in `scaffold.toml` mit `sh -c` aus.
3. Initialisiert ein Git-Repository.
4. Registriert das Verzeichnis als lokalen Tap.

`--agent` benennt den Start-Agenten und ist standardmäßig der Repo-Name. Der Name besteht aus Kleinbuchstaben, Ziffern und
Bindestrichen, beginnt mit einem Buchstaben und hat kein `:`. Der Start-Agent wird nach `agents/<name>/default.toml` geschrieben, sein
Tag ist `<name>`. Starte ihn mit diesem Namen:

```bash
octomind run my-agents
```

Um Ausgabeverzeichnis und Start-Agent gemeinsam zu wählen:

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

Nutze beim Veröffentlichen eine Tap-ID unter deinem eigenen GitHub-Konto. Die entfernte Installation erwartet ein Repository namens
`octomind-<repo>`; für `myorg/my-agents` ist das `myorg/octomind-my-agents`.

### Eingebauter Tap

Der Standard-Tap `muvon/tap` ist immer vorhanden und steht **hinter den Taps, die du hinzufügst**. Er wird beim ersten Einsatz automatisch
geklont und lässt sich weder hinzufügen (`tap muvon/tap` wird abgelehnt) noch entfernen (`untap muvon/tap` wird abgelehnt).

Der Abschnitt `[registry]` deiner Konfiguration nennt ihn und die bereitzustellende Revision:

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

Beide Schlüssel kommen aus deiner Konfiguration; Octomind hat keinen eingebauten Fallback dafür. Das Konfigurations-Upgrade schreibt sie
aus der Vorlage. Mit `octomind tap` hinzugefügte Taps folgen ihrem Standard-Branch.

## Tap-Priorität

Bei einer nicht gecachten Manifestsuche gilt:

1. Vom Nutzer hinzugefügte Taps (in Reihenfolge des Hinzufügens)
2. Eingebauter Standard-Tap (`muvon/tap`)
3. Dein persönlicher Tap mit den Agenten, die du mit `tap(action="persist")` gespeichert hast

Bietet mehr als ein Tap denselben Agentennamen, **hat der zuerst gelistete Vorrang**, und eine Logzeile auf Debug-Ebene wird ausgegeben
(`'…' found in multiple taps — using first match`). Auch bei Skills hat der erste Vorrang. Fähigkeitsverweise ohne Präfix in Manifesten versuchen
zuerst den eigenen Tap des Agenten; fest gebundene Verweise und Anbieter-Überschreibungen schränken die Suche weiter ein, siehe unten.

## Aufbau eines Taps

Ein Tap ist ein Git-Repository (oder lokales Verzeichnis) mit:

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

Jedes Verzeichnis unter `agents/` ist ein **Namensraum**. Seine `default.toml` ist der **Basis-Agent** des Namensraums mit dem Tag
`<namespace>`. Jede andere `<variant>.toml` ist eine **Variante** mit dem Tag `<namespace>:<variant>`. Das Tag `<namespace>:default`
ist der Basis-Agent, seine kanonische Form ist `<namespace>`. Ein Namensraum darf Varianten und keine `default.toml` enthalten. Ein Skill
unter `agents/<namespace>/skills/` gehört zu diesem Namensraum. Siehe [Skills](#skills).

> Beim Arbeiten mit Taps gibt es zwei verschiedene Dateien: das **Tap-Repo auf der Disk** (der Baum oben — `agents/`, `deps/`,
> `capabilities/`, `workflows/` und `plugins/`) und **deine `config.toml`** (in der `[taps]`, `[capabilities]` und `[registry]`
> stehen). Jeder TOML-Ausschnitt unten nennt, zu welcher Datei er gehört.

## Agenten-Manifeste

Agenten-Manifeste sind TOML-Dateien unter `agents/<namespace>/default.toml` (Basis-Agent) und `agents/<namespace>/<variant>.toml`
(Variante). Namensraum und Variante bestehen aus Kleinbuchstaben, Ziffern und Bindestrichen und beginnen mit einem Buchstaben. Ein
symbolischer Link unter `agents/<namespace>/` wird nicht als Agent gelistet, aber einer, der per reinem Dateinamen auf ein Manifest
desselben Verzeichnisses zeigt (`chief.toml -> default.toml`), ist ein **Alias**: so hält ein Tap einen alten Agentennamen am Leben.
`<namespace>:chief` startet dann den Agenten hinter dem Link, eine unter dem alten Namen gespeicherte Sitzung wird als dieser Agent
fortgesetzt, und das Log sagt auf Info-Ebene `` `<tag>` is an alias of `<target>`; using `<target>` ``. Tag-Vervollständigung und
Agentenlisten lassen den Alias weg. Ein Link aus dem Verzeichnis hinaus ist kein Alias, und ein echtes Manifest gleichen Namens ist ein
eigener Agent und wird nie umgeleitet. Eine Datei `agents/<name>.toml` direkt unter `agents/` ist ein Fehler, der den nötigen Pfad nennt,
`agents/<name>/default.toml`. Eine Variante ist ein vollständiges eigenes Manifest; sie erbt nichts vom Basis-Agenten. Für die Entdeckung
sind die Kopfkommentare `# Title:` und `# Description:` erforderlich: Das Tool `tap` gleicht deine Aufgabe mit ihnen ab, um
einen Agenten zu wählen. Die Shell-Autovervollständigung von `octomind run` nutzt sie **nicht**; sie leitet das Tag rein aus dem Dateinamen ab:

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

Der `name` der Rolle wird **immer aus dem Tag erzwungen** — der Agentenname wird in `name` des ersten `[[roles]]`-Eintrags geschrieben
und überschreibt jeden dort deklarierten Wert. Deklariere `name` für die Lesbarkeit, behandle aber das Dateinamen-Tag als maßgeblich.
Manifeste können beliebige Konfigurationsabschnitte enthalten: Rollen, Befehle, MCP-Server usw.

`octomind run <tag>` startet diesen Agenten. `octomind run developer` startet `agents/developer/default.toml`, und
`octomind run acme:reviewer` startet `agents/acme/reviewer.toml` eines privaten Taps. Eine unbekannte Variante ist ein Fehler, der die
Agenten des Namensraums auflistet. Eine Spezialität eines Agenten ist ein Skill, die Variante die Ausnahme; siehe
[Skill oder Variante](#skill-oder-variante).

Braucht die Rolle Tools zum Verwalten ihrer Konfiguration (`mcp` / `skill` / `capability`), nimm `"runtime"` in `server_refs` auf. Nimm
`"orchestration"` für `tap`, `schedule` oder `monitor`. Die Planung macht ein Plugin, kein Tool, und `core` braucht es nur für das bedingte
`recall`, wenn Attention bzw. Governance der Komprimierung aktiviert ist.

## Skill oder Variante

Ein Agent deckt ein ganzes Arbeitsfeld ab und tut die Arbeit selbst. Eine Spezialität darin (ein Verfahren, ein Format, eine
Rechtsordnung, eine Plattform) ist ein Skill im Namensraum des Agenten. Das ist der Standard, und so ist der Community-Tap `muvon/tap`
gebaut: 36 Basis-Agenten, Hunderte Skills im Besitz von Namensräumen, keine Varianten.

Eine Variante (`<namespace>:<variant>`) ist die Ausnahme. Sie ist für einen privaten Tap und nur dann, wenn ein Skill die Aufgabe nicht erfüllen kann.
Entscheide, indem du in dieser Reihenfolge fragst:

1. Braucht der Agent zusätzliche Anweisungen für ein Verfahren, ein Format, eine Rechtsordnung oder eine Plattform? Schreibe einen Skill.
2. Braucht er zusätzliche Tools über den Basis-Agenten hinaus? Schreibe einen Skill, der sie per `capabilities:` im Frontmatter mitbringt.
3. Braucht er eigenen System-Prompt und eigene Identität, eigene Fähigkeiten (weniger oder andere Tools), eigenes Modell oder eigene
   Sicherheitsregeln? Schreibe eine Variante.

Eine Variante ist ein vollständiges eigenes Manifest, alles, was sie vom Basis-Agenten wiederholt, muss also von Hand synchron gehalten
werden.

## Skills

Jeder Tap-Skill liegt unter `agents/<namespace>/skills/<skill>/SKILL.md`. Sein Besitzer-Namensraum ergibt sich aus diesem Pfad und
umfasst den Basis-Agenten und jede Variante. Octomind ignoriert das alte Verzeichnis `skills/` auf oberster Tap-Ebene und jedes `domains:`
im Frontmatter von Tap-Skills. Verschiebe jeden alten Skill unter seinen Besitzer-Namensraum und entferne das Feld; die separate
`domains`-Schranke der Fähigkeiten bleibt unverändert.

Regeln, Workflow-Schritte, `OCTOMIND_SKILLS` und Laden per Namen ohne Präfix aktivieren Tap-Skills nur im Besitzer-Namensraum. Manuelle
Listen umfassen alle installierten Tap-Namensräume. Mit `/skill <namespace>/<name>` oder dem Tool `skill` mit derselben Referenz leihst
du Anweisungen eines anderen Namensraums, ohne Fähigkeiten oder Validatoren zu aktivieren. Für Arbeit, die dessen Tools braucht, starte
den Spezialisten oder delegiere an ihn. Siehe [Skills](../usage/15-skills.de.md).

Skills gibt es **nicht nur in Taps**. Sie werden (der erste Treffer hat Vorrang, nach Name entdoppelt) in dieser Reihenfolge aufgelöst: Taps, dann
`<workdir>/.agents/skills/`, dann `~/.agents/skills/`. Danach werden Skills aus Agent Plugins durchsucht, dann solche, die ein Plugin wie
Besydr erzeugt. Spätere Quellen können einen schon per Name gefundenen verfassten Skill nicht verdecken. Die Besitzregel der Taps ändert
diese Quellen nicht. [Skills über MCP](../usage/07-mcp-tools.de.md#skill--skills-aus-taps-verwalten) sind ein eigener Mechanismus: das Tool
`skill` lädt sie von verbundenen Servern, nicht aus Tap-Verzeichnissen.

Ein Skill darf im Frontmatter `capabilities: [...]` deklarieren. Die volle Aktivierung lädt deren Server; ein manuelles Laden über
Namensräume hinweg nicht. Das Vergessen eines Skills gibt alle von ihm gehaltenen Server-Verweise frei; alter eingefügter Inhalt wird bei
der nächsten Komprimierung aufgeräumt.

### Aufbau eines Skills

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### Skills in der Sitzung nutzen

MCP-`skill`-Aufrufe nutzen diese JSON-Argumente. Liste zuerst die Skills und nutze dann einen exakten installierten Namen (hier
`code-review`):

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

Anleitungen zum Verfassen und vollständige `SKILL.md`-Beispiele stehen unter [Skills](../usage/15-skills.de.md).

Bei der Aktivierung werden die Skill-Anweisungen und ein Ressourcenkatalog aus Skripten, Referenzen und Assets in den Kontext
eingefügt; Ressourcenpfade sind absolut.

## Manifest-Platzhalter

INPUT- und ENV-Platzhalter werden während der [Auflösungs-Pipeline](#über-die-cli) aufgelöst, vor den Abhängigkeitsskripten und der
MCP-Initialisierung. CWD wird später beim Rendern der Prompts aufgelöst. Maskiere jedes Literal, das nicht ersetzt werden soll, durch
Verdoppeln der Klammern (`{{{{INPUT:KEY}}}}`).

- **`{{INPUT:KEY}}`** — dauerhafter Wertespeicher. Wird **einmal** beim Nutzer erfragt, dann in `inputs.toml` im Datenverzeichnis
  gespeichert und bei jedem späteren Lauf wiederverwendet. Nutze ihn für Zugangsdaten und IDs, die du nur einmal eingeben willst. Tap-Läufe,
  `octomind acp` und `octomind server` können nicht nachfragen und scheitern deshalb an einem fehlenden Wert. Fülle die Inputs
  vor unbeaufsichtigten Läufen aus.

- **`{{ENV:KEY}}`** — Umgebungsvariable. Ist `KEY` gesetzt, auch als leere Zeichenkette, wird er direkt genutzt; sonst wird der Nutzer
  gefragt, der Wert an `./.env` im aktuellen Verzeichnis angehängt (beim nächsten Lauf automatisch geladen) und im laufenden Prozess
  gesetzt.

- **`{{CWD}}`** — das aktuelle Arbeitsverzeichnis zur Laufzeit (von der Prompt-Platzhalter-Schicht aufgelöst, z. B. in einem
  `system`-Prompt einer Rolle).

Ruft ein Agent `tap(action="run", prompt=…)` auf, wählt Octomind den Ziel-Agenten aus denen, die der Aufrufer erreichen darf:

- Ein Basis-Agent mit der Fähigkeit `orchestration` erreicht ohne Header die Varianten des eigenen Namensraums.
- Der Header `# Uses:` eines Basis-Agenten ergänzt Agenten: eine kommagetrennte Liste mit Einträgen `<namespace>`,
  `<namespace>:<variant>` oder `*` für jeden anderen Agenten, Varianten eingeschlossen. Ein Agent mit dem Header deklariert die Fähigkeit
  `orchestration`. Ein leerer Eintrag, der eigene Name oder ein nicht existierender Agent ist ein Fehler beim Laden.
- Eine Variante hat keinen Header `# Uses:` (Octomind liest keinen) und erreicht nur Kopien von sich selbst.
- Ein Aufrufer, der kein Tap-Agent ist, etwa eine Rolle aus deiner lokalen Konfiguration, erreicht jeden installierten Agenten.

```toml
# agents/assistant/default.toml
# Uses: *
```

Im Community-Tap ist `assistant` der einzige Agent mit `# Uses: *`; andere Agenten mit `orchestration` listen die Agenten, die einen Teil
ihrer Arbeit übernehmen. Im Tap-Checkout zeigt `grep -H '^# Uses:' agents/*/default.toml` die aktuellen Übergaben. Ein Agent, der keinen
anderen erreicht, kann trotzdem Kopien von sich mit `tap` starten (siehe
[Aus einer Sitzung heraus](#aus-einer-sitzung-heraus--das-orchestrierungs-tool-tap)).

Nutze zum Beispiel ein gespeichertes Projektlabel und eine per Umgebung gelieferte Service-URL in einem Manifest:

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

Führe es einmal interaktiv aus, um `PROJECT_LABEL` zu beantworten; eine vorhandene `.env` wird beim CLI-Start geladen und überschreibt
Umgebungswerte des Prozesses, halte `SERVICE_URL` darin also passend zu deinem gewünschten Wert:

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## Abhängigkeiten (`[deps]`)

Agenten-Manifeste (und Anbieterdateien von Fähigkeiten) deklarieren externe Tool-Abhängigkeiten unter `[deps] require`:

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

Jeder Eintrag ist eine Zeichenkette `org/tool`, die auf ein Skript unter `<tap_root>/deps/<org>/<tool>.sh` zeigt (z. B. `local/git` →
`deps/local/git.sh`). Flache Namen werden syntaktisch nicht abgelehnt; sie lösen direkt zu `deps/<name>.sh` auf und funktionieren nur,
wenn die Datei existiert. Die Skripte:

- Laufen nacheinander mit `bash`, **bei jeder Auflösung** eines Agenten-Tags (nicht nur beim ersten Lauf) — sie müssen **idempotent**
  sein: sofort Exit `0`, wenn das Tool schon installiert ist, ungleich null zum Abbrechen.
- Laufen **nach** der Auflösung der Platzhalter `{{INPUT}}`/`{{ENV}}` und **vor** der MCP-Initialisierung.
- Ausführungsvertrag: stdin ist null, stdout wird unterdrückt (für Octomind reserviert), stderr wird erfasst und bei Fehlschlag in der
  Fehlermeldung gezeigt; Exit `0` = ok, ungleich null = Abbruch mit Fehler.

Ein Prüfskript unter `deps/local/git.sh` kann klar scheitern, wenn die Voraussetzung fehlt:

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## Fähigkeiten

Eine zur Laufzeit entdeckbare Fähigkeit braucht Metadaten und mindestens eine Anbieterdatei:

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml` trägt die von allen Anbieterdateien geteilten Metadaten:

| Schlüssel | Anforderung | Verhalten |
|-----|-------------|----------|
| `triggers` | Nicht leeres Array | Phrasen für die semantische Auto-Aktivierung; das Laden zur Laufzeit lehnt fehlende oder leere ab. |
| `domains` | Optionales Array von Namensräumen; leer heißt universell | Die Laufzeit-Aktivierung verlangt, dass der Namensraum des laufenden Agenten gelistet ist, etwa `developer` für `developer` und `developer:acme`. |

Die Domain-Schranke gilt für die Auto-Aktivierung zur Laufzeit, `capability list`/`discover`/`enable` und `OCTOMIND_CAPABILITIES`. Die
statische Erweiterung `capabilities = [...]` in einem Agenten-Manifest liest die Anbieterverdrahtung direkt und setzt diese Schranke nicht
durch. Jede Anbieterdatei trägt `[deps]`, `[roles.mcp]`-Verweise und Tool-Filter sowie optional `[[mcp.servers]]`-Definitionen.

Für `capabilities/git-tools/config.toml`:

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

Speichere die Fähigkeitsdateien im zuvor angelegten Tap `octomind-my-agents` und behalte das Skript `deps/local/git.sh` aus dem
Abhängigkeitsbeispiel. Diese Metadaten-Schlüssel liest die Registry, nicht die oberste Octomind-Konfiguration. Lege den Standard-Anbieter
an:

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

Das ist eine reine Abhängigkeits-Fähigkeit: ihre Aktivierung prüft, dass Git installiert ist, und legt keine zusätzlichen MCP-Tools offen.
Ein Anbieter kann für die statische Manifest-Erweiterung auch einen vorhandenen konfigurierten Server binden:

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

Hier ist `[roles.mcp]` ein Stück, das Octomind in das Agenten-Manifest einfügt; es deklariert keine Rolle. Behalte in einem
Agenten-Manifest `[[roles]]` mit ausdrücklichem `name`. Die Aktivierung zur Laufzeit braucht konkrete `[[mcp.servers]]`-Verdrahtung oder
zu installierende Abhängigkeiten; ein Fragment nur mit Verweisen ist für die statische Erweiterung.

### Fähigkeiten referenzieren

Fähigkeitsverweise — `capabilities = [...]` in einem Manifest, `capabilities: [...]` im Skill-Frontmatter,
`capability(action="enable", name="git-tools")` und `OCTOMIND_CAPABILITIES` — nehmen dieselben drei Formen:

- `git-tools` — in den Taps der Reihe nach gesucht, der erste Treffer hat Vorrang (ein Manifest versucht zuerst den eigenen Tap).
- `octomind/git-tools` — sucht nur im eingebauten Basis-Tap; scheitert, wenn er die Fähigkeit nicht ausliefert.
- `myorg/git-tools` — fest an den ersten verbundenen Tap mit Besitzer `myorg` gebunden.

Die feste Bindung zählt, wenn ein Tap eines Dritten eine Fähigkeit unter demselben Namen wie eine Basis-Fähigkeit liefert: ein Verweis
ohne Präfix löst zum zuerst gelisteten Tap auf. Die `[deps]`-Skripte einer gebundenen Fähigkeit laufen gegen ihren eigenen Tap, nicht gegen den
des referenzierenden Agenten. Anbieter-Überschreibungen (unten) und das Register aktiver Fähigkeiten nutzen den Namen ohne Präfix als Schlüssel,
`myorg/git-tools` und `git-tools` sind nach dem Laden also dieselbe Fähigkeit.

Ersetze zum Beispiel die frühere `agents/developer/default.toml` in deinem lokalen Tap durch dieses Manifest. Setze die
Fähigkeitsverweise auf oberste Ebene, vor jeden Tabellenkopf:

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

Für die Aktivierung zur Laufzeit liste zuerst die verfügbaren Fähigkeiten und wähle einen exakten Namen:

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

Um sie beim Start für eine Rolle der Domain developer anzufordern:

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### Anbieter-Überschreibungen

Um einen anderen Anbieter zu wählen, lege zuerst seine Datei an. Dieses Beispiel nutzt dieselbe Abhängigkeitsprüfung:

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

Wähle dann diesen Anbieter in `config/config.toml`:

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

Das wählt `capabilities/git-tools/local.toml` im Tap. Ohne Überschreibung ist der Dateiname `default.toml`.

## Modell-Überschreibungen

Setze in deiner Konfiguration ein bevorzugtes Modell für bestimmte Tap-Agenten:

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

Ein Schlüssel ist ein Tag oder ein Namensraum. `"acme:reviewer"` gilt für diese Variante; `"acme"` gilt für den Basis-Agenten und jede
Variante ohne eigenen Schlüssel, und ein exaktes Tag schlägt seinen Namensraum. Ein unter einem Alias des Agenten geschriebener Schlüssel
gilt nach dem exakten Tag und vor dem Namensraum.

Das ersetzt nur den Namen des Hauptmodells für `octomind run my-agents`; andere Parameter erben von `[model]`, sofern die Rolle sie nicht
überschreibt. Vorrang haben explizite Laufzeitfelder, dann das Rollenprofil des Manifests, dann die Tap-Namenszuordnung, dann `[model]`.

## Tap-Agenten nutzen

### Über die CLI

Starte einen Tap-Agenten mit seinem Namen:

```bash
octomind run my-agents
```

Das nutzt den oben angelegten Start-Agenten. Die auf deinem Rechner installierten Tags findest du mit:

```bash
octomind complete run
```

`octomind run` ohne Argument startet die Konfiguration `default`, das ist `assistant`. Definiert deine Konfiguration eine Rolle mit dem Namen
eines Tap-Agenten, hat die Rolle Vorrang. Dasselbe gilt für `octomind acp` und den Befehl `/role`. Der Parameter `role` von
`tap(action="run")` wählt eine installierte oder sitzungsprivate Tap-Rolle, nie eine lokale Konfigurationsrolle. Ein Tag mit `:`, das kein
Tap hat, ist ein Fehler: er listet die Agenten des Namensraums oder sagt, dass das Tag in keinem installierten Tap ist.

Um einen sitzungsprivaten Spezialisten zu definieren, rufe `tap(action="create")` auf und starte dann das zurückgegebene Rollen-Tag. Der
Spezialist hat keine Tools, sofern nicht ausdrücklich gewährt. `tap(action="persist")` speichert ihn ohne Freigabefrage im persönlichen
Tap, `tap(action="unpersist")` löscht ihn; siehe das [Delegationsbeispiel](../use-cases/05-multi-agent-delegation.de.md).

Um einen Agenten in einer Nur-Lese-Sitzung zu starten (vom Nutzer konfigurierte Skripte wie Guardrail-Hooks laufen trotzdem; `/run` und
`/workflow` werden verweigert), füge `--readonly` hinzu; siehe [Nur-Lese-Sitzungen](../usage/05-sessions.de.md#nur-lese-sitzungen).

Löst sich ein Name zu einem Tap-Agenten auf, durchläuft Octomind die volle Auflösungs-Pipeline:

1. **Holen** des passenden Agenten-Manifests aus den Taps (der erste Treffer hat Vorrang; lokal gecacht — siehe [Manifest-Caching](#manifest-caching))

2. **Fähigkeiten erweitern** — jedes im Manifest deklarierte `capabilities = [...]` wird aufgelöst und eingefügt (siehe
  [Fähigkeiten referenzieren](#fähigkeiten-referenzieren)). Eine Fähigkeit, deren Verdrahtung ein nicht gesetztes oder leeres
  `{{ENV:KEY}}` referenziert, wird samt Abhängigkeiten und Servern übersprungen, dieselbe Schranke wie bei der Auto-Aktivierung; der Agent
  startet also ohne das Tool, statt nach dem Schlüssel zu fragen.

3. **Platzhalter auflösen** — `{{INPUT:KEY}}` (einmal fragen, gecacht) und `{{ENV:KEY}}` (Umgebungswert, auch eine ausdrücklich leere
  Zeichenkette, oder erfragter `.env`-Fallback) werden ersetzt (siehe [Manifest-Platzhalter](#manifest-platzhalter))

4. **Abhängigkeitsskripte ausführen** — alle Skripte aus `[deps] require = [...]` laufen vor der MCP-Initialisierung (siehe
  [Abhängigkeiten](#abhängigkeiten-deps))

5. **Das Tag einsetzen** als Rollenname (der Agentenname wird zum `name` der Rolle)
6. **Zusammenführen** des Manifests mit der Konfiguration und die Sitzung starten

Braucht ein Manifest einen fehlenden Wert, kann die Auflösung vor Sitzungsstart auf stderr fragen. Liefere Zugangsdaten, bevor du
ACP-Agenten und Tap-Läufe automatisierst; erwarte nicht, dass ihr stdin für die interaktive Eingabe verfügbar ist.

### Aus einer Sitzung heraus — das Orchestrierungs-Tool `tap`

In einer laufenden Sitzung kann das Modell mit dem Tool `tap` des eingebauten Servers `orchestration` eine Aufgabe an einen anderen Agenten
übergeben. Octomind ordnet den Prompt einem Agenten zu. Das Modell kann auch einen per `role`, einem Agentennamen, nennen. Ein Agent kann
so Kopien von sich starten (`role` auf den eigenen Namen oder kein `role`, wenn er keinen anderen erreicht), und `readonly: true` startet eine
Nur-Lese-Kopie.

Der gestartete Agent weiß, dass er an einen anderen berichtet, weil octomind seinem System-Prompt einen Abschnitt `<delegated_run>`
hinzufügt. Niemand kann ihm mitten im Lauf antworten, er fragt also nicht: er nimmt die vernünftigste Lesart des Auftrags, bringt ihn zu
Ende und nennt seine Annahmen. Ein Schritt, der dem ausdrücklichen Ja des Nutzers vorbehalten ist (löschen, deployen, senden,
veröffentlichen, bezahlen), bleibt ungetan, außer der Auftrag nennt genau diesen Schritt, und die Schlussnachricht meldet ihn. Die
Schlussnachricht beginnt mit dem Ergebnis. Ein Auftrag trägt also Aufgabe, Belege und Abnahmeprüfungen und braucht keine Zeilen wie
„do not ask“ oder „return the complete result“. Gepipte und JSONL-Läufe, auch Workflow-Schritte, bekommen dieselben Regeln in einem
Abschnitt `<autonomy>`.

Dies sind JSON-Argumentobjekte für einzelne MCP-Aufrufe:

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

Nimm statt der beispielhaften ID unten die tatsächliche `id`, die `run` zurückgegeben hat:

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

Nach dem Stopp oder Ende eines Laufs setzt du ihn in derselben Elternsitzung fort:

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` überschreibt optional das Modell des Kindes, ohne die Rolle zu ändern. Ohne Angabe nutzt ein neuer Lauf das konfigurierte Modell und
ein fortgesetzter das gespeicherte.

`effort` überschreibt optional den Reasoning-Effort des Kindes (`none`, `low`, `medium`, `high`, `xhigh` oder `max`). Ohne Angabe nutzt ein
neuer Lauf die Stufe der Rolle und ein fortgesetzter die, mit der er begonnen hat.

`workdir` ist standardmäßig das Verzeichnis der Elternsitzung. Fortsetzen nutzt die ursprüngliche Rolle und das Verzeichnis und lehnt einen
schon laufenden Job ab. Jobs werden in der Elternsitzung geführt, `list` ist also eine Lauf-Liste, nicht der Katalog installierter Rollen.

Um zu einer Absicht passende Fähigkeiten in der laufenden Sitzung zu aktivieren, nutze die zusätzliche Aktion `capability`:

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

Jeder `run` gibt eine Lauf-ID der Form `tap-<role-with-dashes>-<word>-<word>` zurück (z. B. `tap-my-agents-red-door` für `my-agents`). Keine
zwei Läufe bekommen dasselbe Wortpaar, und benachbarte Läufe teilen kein Wort. Nutze die ID, um einen Lauf zu `stop`pen oder fortzusetzen
(gib sie bei einem späteren `run` als `session` zurück).

Ohne `role` [ordnet](../usage/07-mcp-tools.de.md#agentenzuordnung) `run` den Auftrag zuerst erreichbaren Agenten-Headern zu und dann einer
Mischung aus Headern und Metadaten eigener Skills im ganzen Katalog. Nur ein erreichbarer Agent kann gewinnen. Ein Urteil eines Plugins
kann den Scorer nicht überstimmen. Passt keiner der Durchgänge, startet `run` nichts und liefert einen Fehler, der mit
`No agent was matched to this task.` beginnt und die nächsten erreichbaren Header nennt. Ein ausdrücklich genanntes erreichbares `role`
umgeht das Matching. Das Matching braucht das lokale Embedding-Modell. Läufe laufen immer im Hintergrund; die Antwort kommt als
Nutzernachricht im nächsten Zug an. Das volle Schema steht unter [MCP-Tools — `tap`](../usage/07-mcp-tools.de.md#tool-tap-agenten-aus-taps-ausführen).

## Häufige Fragen

| Symptom | Was du prüfst |
|---------|---------------|
| GitHub-Klon scheitert | Tap `user/repo` bedeutet `user/octomind-repo`; prüfe das Repository und deine Git-Zugangsdaten. |
| Lokale Änderungen erscheinen nicht | Symlinks sind live, aber ein frischer Manifest-Cache hat Vorrang. Prüfe die gecachte Datei des Tags. |
| Ein entfernter Tap-Agent löst trotzdem auf | Das Entfernen eines Taps löscht gecachte Manifeste nicht. |
| Entdeckung scheitert an Metadaten | Füge nicht leere Kopfkommentare `# Title:` und `# Description:` vor der ersten TOML-Tabelle ein. |
| Hintergrundlauf scheitert an einem fehlenden Wert | Fülle zuerst die INPUT- und ENV-Werte in einem interaktiven Lauf aus. |
| Eine Fähigkeit ist nicht verfügbar | Prüfe die gewählte Anbieterdatei, den exakten Namen bzw. Präfix und die Domain-Schranke zur Laufzeit. |
| Eine Modell-Überschreibung scheint ignoriert | Der ausdrückliche Modellname einer Rolle und die Laufzeit-Überschreibung haben Vorrang vor `[taps]`. |

Für kurzlebige Cache-Experimente nutze dies in `config/config.toml`:

```toml
[registry]
cache_ttl_hours = 0
```

Eine vorhandene Datei wird noch vor dem Auffrischen im Hintergrund zurückgegeben. Um ein synchrones Lesen für ein lokal geändertes Manifest
zu erzwingen, entferne nur seine gecachte Kopie:

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## Speicherung

Alle Pfade unten sind relativ zum Datenverzeichnis: `OCTOMIND_DATA_DIR`, falls gesetzt, sonst `~/.local/share/octomind` auf macOS/Linux
oder `%LOCALAPPDATA%/octomind` unter Windows. Tap-Registrierungen stehen in `taps.toml`; `[taps]` in `config/config.toml` enthält
Modell-Überschreibungen, nicht die Quellenliste der Registry. Taps liegen in `taps/`. Ein Tap namens `user/repo` liegt unter
`taps/<user>/octomind-<repo>/` — das erste Pfadsegment ist der Nutzername, und jedes Repo-Verzeichnis hat das Präfix `octomind-`:

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

GitHub-Taps werden von `github.com/<user>/octomind-<repo>` geklont (beachte das Präfix `octomind-` am Repo-Namen) und beim vollen Laden der
Taps synchronisiert, höchstens alle 15 Minuten und sofort beim ersten Lauf einer neuen octomind-Version. Das Auflisten und Vervollständigen von Agentennamen liest
die lokale Kopie ohne Sync. Lokale Taps sind Live-Symlinks, die Agentenauflösung nutzt aber den separaten Manifest-Cache unten. Der
Standard-Tap `muvon/tap` wird beim ersten Einsatz automatisch geklont.

Der Klon eines GitHub-Taps ist ein Nur-Lese-Spiegel: jeder Sync setzt ihn auf den Standard-Branch upstream zurück (den eingebauten Tap: auf
`[registry] ref`) und verwirft lokale Änderungen, Commits und neue Dateien. Scheitert ein Sync des eingebauten Taps, gibt Octomind eine
Zeile auf stderr aus (`Could not update tap … The previous checkout is still in use.`) und versucht es beim nächsten Start erneut. Um Agenten
anzupassen, nutze einen lokalen Tap oder pushe in das Repository des Taps.

Der Sync läuft im Hintergrund. Ein Agentenname, den der Klon noch nicht hat, wartet auf den von diesem Lauf gestarteten Sync, bis zu
30 Sekunden, und wird dann noch einmal gesucht, ein seit dem letzten Sync veröffentlichter Agent löst also beim ersten Versuch auf.

### Manifest-Caching

Geholte Agenten-Manifeste werden getrennt von den Tap-Repos gecacht, unter:

```text
agents/<tag>.<source>.toml
```

Das `:` eines Varianten-Tags wird als `_` geschrieben, `acme:reviewer` wird also als `agents/acme_reviewer.<source>.toml` gecacht. `<source>`
ist der Tap des Manifests; beim eingebauten Tap enthält er auch `[registry] ref`, wobei andere Zeichen als Buchstaben, Ziffern, `-` und `.`
als `_` geschrieben werden. Ein aus anderem Tap oder ref gecachtes Manifest ist eine andere Datei, ein Wechsel von `[registry] tap` oder
`ref` liefert also nie ein altes.

Die Cache-Lebensdauer steuert `[registry] cache_ttl_hours` in deiner Konfiguration (Standard `24`):

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

Ist ein gecachtes Manifest **frisch**, wird es direkt genutzt. Ist es **veraltet, aber vorhanden**, wird die gecachte Kopie sofort
zurückgegeben und im Hintergrund aufgefrischt — eine Änderung kann also verborgen bleiben, bis die Frist abläuft und das Auffrischen
gelingt. Eine geänderte Tap-Priorität oder ein entfernter Tap macht diesen Tag-Cache nicht ungültig. Ohne Cache wird das Manifest synchron
aus den Taps geholt (der erste Treffer hat Vorrang) und in den Cache geschrieben.

Gespeicherte `{{INPUT:KEY}}`-Antworten liegen neben dem Cache in `inputs.toml` im Datenverzeichnis.

> Ein Tag `<name>@version` wird angenommen (das Segment `@version` wird geparst), aber derzeit nicht genutzt — Versionsbindung wird noch
> nicht durchgesetzt.

## Siehe auch

- [Tap-Verwaltung](../../src/agent/taps.rs), [Gerüstbau](../../src/agent/tap_scaffold.rs) und [Manifest-Auflösung](../../src/agent/resolver.rs).

- [Parsen von Registry und Fähigkeiten](../../src/agent/registry.rs), [Input-Ersetzung](../../src/agent/inputs.rs),
  [Abhängigkeitsskripte](../../src/agent/deps.rs) und [tap-Tool](../../src/mcp/orchestration/tap.rs).

- [MCP-Tools](../usage/07-mcp-tools.de.md) — Argumente der Tools `tap`, `mcp`, `skill` und `capability`.
- [Skills](../usage/15-skills.de.md) — Regeln zum Verfassen und Aktivieren von Skills.
- [Workflows](../usage/09-workflows.de.md) — Tap-Workflow-Dateien und Ausführung über die CLI.
- [Konfigurationsreferenz](../reference/03-config-reference.de.md) — Rollen- und Modelleinstellungen.
- [ACP-Protokoll](02-acp-protocol.de.md) — Protokoll der Tap-Läufe, im Sitzungsprozess oder über stdio eines Kindprozesses.
