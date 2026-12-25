# Token-Effizienz: LLM-Token-Verbrauch und Kosten senken

Senke den LLM-Token-Verbrauch, indem du Tool-Schemata mit Fähigkeiten auf Abruf schlank hältst und den Kontext prüfst, den deine Sitzung
sendet. Diese Anleitung behandelt die Aktivierung zur Laufzeit, die Verdrängung von Tools (deren erneutes Entladen) und die Grenzen dieser Mechanismen.

## Loslegen

Beginne mit einer Rolle, die die Laufzeit-Tools hat, sieh dir ihre aktuellen Tools an und bitte dann um die benötigte Fähigkeit:

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

Fähigkeiten sind Pakete aus installierten Taps. Weniger optionale Pakete zu laden kann den Kontext der Tool-Schemata verkleinern; die Ersparnis hängt
von den tatsächlichen Schemata ab. Statische Rollenserver bleiben von der Verdrängung zur Laufzeit ausgenommen.

## Aktivierung konfigurieren

Das sind Einstellungen auf oberster Ebene; setze sie in deiner Konfiguration vor jede TOML-Tabelle:

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| Einstellung | Ausgelieferter Standard | Zweck |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | Vor Anfragen die frische Nutzerabsicht gegen Auslöser der Fähigkeiten abgleichen |
| `mcp_response_tokens_threshold` | `20000` | Kontext einzelner Tool-Ergebnisse begrenzen |
| `max_session_tokens_threshold` | `300000` | Konfigurierte Kontextdecke der Sitzung, zusätzlich durch die Modellkapazität begrenzt |

Zur Komprimierung des Verlaufs siehe [Komprimierung](08-compression.de.md). Das Verdichten zu großer Tool-Ergebnisse macht das Plugin Besydr, nicht
Octomind; siehe [Besydr-Plugin](14-supervisor.de.md) und [Mechanik von Besydr](https://besydr.com/docs/mechanics). Die Verdrängung von Fähigkeiten
verkleinert keinen früheren Gesprächstext.

### Aufbau einer Fähigkeit

Jede Fähigkeit besteht aus zwei Dateiarten:

- **`config.toml`** — Metadaten der Fähigkeit, für alle Anbieter gemeinsam. Enthält das **erforderliche** Array `triggers = [...]` (die Sätze, die
  automatische Aktivierung und `discover` steuern) und ein **optionales** Array `domains = [...]` (die Namensräume, die sie laden dürfen; ein
  Namensraum ist das Agent-Tag ohne `:<variant>`). Fehlt `config.toml` oder hat es kein nicht leeres String-Array `triggers`, löst die Fähigkeit nicht
  auf.
- **`<provider>.toml`** — anbieterspezifische MCP-Verdrahtung: `[[mcp.servers]]`, `server_refs`, `allowed_tools` und `[deps]`. Der Anbietername kommt
  aus der Konfigurations-Map `[capabilities]` (`<name> = "<provider>"`) und ist standardmäßig das Wort `default`, die Fallback-Datei heißt also
  `default.toml`.

Auslöser stehen in `config.toml`, nie in der Anbieterdatei. Lege zum Beispiel in einem eigenen lokalen Tap
`project-tools/capabilities/project-read/config.toml` an. Erzeuge zuerst das Verzeichnis:

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

Für ein installiertes `octofs` im PATH kann `project-tools/capabilities/project-read/default.toml` enthalten:

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

Hier ist `[roles.mcp]` das Schema der Anbieterdatei einer Fähigkeit, keine Rollendeklaration deiner Nutzerkonfiguration. Registriere das
Tap-Verzeichnis mit diesen Dateien und starte eine neue Sitzung:

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

Benannte Verweise dürfen ohne Präfix (`project-read`), an den Basis-Tap gebunden (`octomind/memory-read`) oder an die Organisation eines verbundenen Taps
gebunden sein (`myorg/project-read`). Der erste verbundene Tap der Organisation hat Vorrang. Anbieterüberschreibungen in `[capabilities]` nutzen den
Namen ohne Präfix, auch bei gebundenen Verweisen. Um den Anbieter `default.toml` des Beispiels ausdrücklich zu wählen:

```toml
[capabilities]
project-read = "default"
```

## Das Tool `capability`

Ein eingebautes MCP-Tool des Servers `runtime`. Der Server `runtime` hat `mcp`, `skill` und `capability`; `orchestration` hat `tap`,
`schedule` und `monitor`; `core` bietet bedingt `recall`. Planung ist kein Tool: ein Plugin besitzt sie (siehe [Besydr-Plugin](14-supervisor.de.md)).

| Aktion | Beschreibung |
|--------|-------------|
| `list` | Alle installierten Fähigkeiten (in der aktuellen Domäne) zeigen, aktive markiert. |
| `discover` | Semantische Suche: `intent="read project files"` bewertet Fähigkeiten nach Ähnlichkeit der Auslöser, verwirft alles bei oder unter der Rauschgrenze 0.2 Kosinus und liefert höchstens die besten 5. |
| `enable` | Die MCP-Server einer Fähigkeit registrieren und verbinden. Die Tools stehen folgenden Modellanfragen zur Verfügung. |
| `disable` | Laufzeit-Aktivierung und ihre Tool-Beiträge entfernen; geteilte bzw. statische Server bleiben aktiv. |

Übergib dem MCP-Tool `capability` je Aufruf ein Argumentobjekt. Die Beispiele zum Aktivieren bzw. Deaktivieren nutzen die lokale Fähigkeit
`project-read` oben:

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` und `disable` sind idempotent. Der Auto-Aktivator und das Vorladen per Umgebung nutzen diese Laufzeit-Registry. Von Skills deklarierte
Fähigkeiten nutzen einen eigenen Weg zum Serverladen mit Referenzzählung; die Grenze von vier aktiven Fähigkeiten im Direktmodus
(`mcp.code_mode = false`, siehe [LRU-Verdrängung](#lru-verdrängung)) gilt für sie nicht. LRU steht für „least recently used“, also
die am längsten ungenutzte.

**Domänen.** Auflisten, Suchen und neues Aktivieren per Name sind auf die *Domäne* der aktuellen Sitzung beschränkt — den Namen des Tags der aktiven
Rolle ohne `:<variant>` (etwa `developer` bei `developer:acme`). Eine Fähigkeit mit nicht leerer `domains`-Liste ist nur für Rollen dieser Domänen
sichtbar; eine leere Liste heißt universell. `list` und `discover` lassen Fähigkeiten anderer Domänen stillschweigend weg, und `enable` **scheitert hart** (mit einem Fehler, der die
nötige Rolle nennt). Siehe [Domänenschranke](#domänenschranke) unten.

### Was „Aktivieren“ tatsächlich tut

Für jeden Block `[[mcp.servers]]` in der `<provider>.toml` der aufgelösten Fähigkeit:

1. Aus `allowed_tools` der Fähigkeit wird ein Tool-Filter je Server berechnet — Namensraum-Präfixe (`playwright:*`) werden zu Namen ohne Präfix (`*`);
   auf andere Server bezogene Muster entfallen.
2. Verzweigung danach, ob der Server schon in der **statischen** Rollenkonfiguration steht:
   - **Schon statisch** (das `capabilities = [...]` des Agentenmanifests brachte ihn beim Start): der Server läuft bereits und wird nicht neu
     registriert. Stattdessen wird der wirksame Filter je Server der Rolle per `runtime_overlay::set_capability_extras` erweitert und die benannten
     Tools werden in der globalen Tool-Map registriert, damit der Dispatch sie routen kann. Weil der Server zur Rolle gehört, baut die Verdrängung
     ihn nie ab — nur die durch das Overlay hinzugefügten Tools dieser Fähigkeit werden entfernt.
   - **Voll dynamisch** (die Fähigkeit brachte den Server zur Laufzeit): er wird in der dynamischen Registry registriert, und
     `dynamic::enable_server` verbindet, holt die Tool-Liste, wendet den Filter an und registriert die Tools.
3. Die Fähigkeit wird mit ihren Einträgen `(server, tools)` in der aktiven Menge erfasst. Nur der Direktmodus führt `last_used`.

Fähigkeiten ohne Block `[[mcp.servers]]`, aber mit nicht leerem `[deps].require`, sind Toolchain-Fähigkeiten (z. B. `programming-nodejs`):
die Aktivierung führt die Installer aus, und das *ist* die Aktivierung. Sie werden mit leerer Serverliste in der aktiven Registry geführt.

## Deterministische automatische Aktivierung

Das Modell vor jedem Zug zu fragen „brauchst du ein Datenbank-Tool?“ würde je Nachricht einen Routing-Zug verbrennen. Stattdessen bettet Octomind die
Nutzernachricht ein und gleicht sie gegen die von Hand geschriebenen Auslöser in der `config.toml` jeder Fähigkeit ab. Kein LLM in der
Routing-Schleife.

### Wann es läuft

In `prepare_for_api_call`, während der Anfragevorbereitung (die Aktivierung selbst verlangt frische Nutzerabsicht):

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`auto_capabilities = true` in `default.toml` ist der Hauptschalter für diesen ganzen Weg. `false` schaltet den automatischen Weg vor Anfragen ab.
Aktivieren per Name, Vorladen per Umgebung, von Skills deklarierte Fähigkeiten und die ausdrückliche Aktion zur Fähigkeitsabsicht von `tap` bleiben
eigene Wege. Letztere nimmt dieses Argumentobjekt am MCP-Tool `tap` und wertet Skills und Fähigkeiten für den Prompt aus:

```json
{"action":"capability","prompt":"read the project source files"}
```

Es passiert still nichts, wenn:

- `config.auto_capabilities` `false` ist (der ganze Aufruf hängt am Hauptschalter).
- Die letzte Nachricht der Sitzung keine frische Nutzernachricht ist (z. B. mitten in einer Tool-Schleife).
- Die bereinigte Nutzernachricht weniger als `MIN_INTENT_NON_WS_CHARS` (8) Nicht-Leerzeichen hat — kurze Bestätigungen wie `ok` oder `do it` werden
  unterdrückt, weil sie verrauschte Embeddings erzeugen, die zufällig die Schwelle gegen einen fremden Auslöser überschreiten können.
- Das lokale Embedding-Modell (`muvon/octomind-embed`) noch nicht bereit ist (lädt beim ersten Start noch).
- Keine zulässige inaktive Fähigkeit Auslöser und alle erforderlichen Umgebungsvariablen hat.
- Kein Wert die Schranke überschreitet.

### Wie es entscheidet

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| Konstante | Wert | Zweck |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | Mindest-Mittel der besten 3 Kosinuswerte für die automatische Aktivierung. |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | Erforderlicher Abstand zwischen Platz 1 und 2. Verhindert, dass ein fast gleichauf liegender Konkurrent mit angeschaltet wird. |
| `AUTO_ACTIVATE_TOP_K` | `3` | Zahl der je Fähigkeit gemittelten Auslöser. Das Mittel der besten K glättet einen verrauschten Auslöser und belohnt trotzdem gut abgestimmte. |

Das sind Compile-Zeit-Konstanten in `src/mcp/runtime/capability.rs`; Routing-Fixtures liegen in `src/mcp/runtime/capability_inline_tests.rs`.

### Warum der Abstand zählt

Zwei Datenbank-Fähigkeiten können über der Schwelle liegen und trotzdem zu nah für eine sichere Wahl. Die Abstandsschranke lässt das System dann
**sich enthalten**. Der Nutzer (oder der Agent in einem späteren Zug per `capability(action="discover")`) liefert das unterscheidende Signal.

### Warum Auslöser statt Beschreibungen

Beschreibungen sind für Menschen geschrieben und nutzen eher abstrakte Fachsprache („PostgreSQL adapter for relational queries“). Nutzernachrichten
sind konkret und handlungsbezogen („I want to look at the slow query in our Postgres prod“). Handgeschriebene Beispielauslöser („query a postgres database“,
„EXPLAIN ANALYZE a slow postgres query“, „look at the postgres schema“) klingen wie das, was Nutzer tippen, deshalb passt das
Kosinus-Mittel der besten K über sie besser zu einer Nachricht.

## Domänenschranke

Eine Fähigkeit kann in ihrer `config.toml` optional `domains = [...]` deklarieren. Die **Sitzungsdomäne** ist der Namensraum des Tags der aktiven
Rolle: der Agent `developer` und seine Varianten laufen in der Domäne `developer`. Die Regel ist einfach:

- **Leeres `domains`** → universell. In jeder Rolle verfügbar (typisch für dateisystemartige Hilfsmittel).
- **Nicht leeres `domains`** → nur verfügbar, wenn die Sitzungsdomäne in der Liste steht.

Das Tool capability filtert auf diesen Wegen nach Domäne; das von Skills deklarierte Serverladen ist ein eigener Weg:

- `capability(action="list")` und `capability(action="discover")` lassen Fähigkeiten anderer Domänen stillschweigend weg.
- Die automatische Aktivierung filtert Fähigkeiten anderer Domänen *vor* dem Einbetten ihrer Auslöser — eine `developer`-Nachricht kann also nie versehentlich
  eine Fähigkeit der Domäne `medical` anschalten.
- `capability(action="enable")` **scheitert hart** bei fremder Domäne mit einem Fehler wie `Capability 'X' is bound to domains ["medical"]; current
  domain is 'developer'. Run the matching role (e.g. octomind run doctor) to access it.`
- Das Laden beim Start per `OCTOMIND_CAPABILITIES` (unten) geht denselben Weg über `enable` und ist ebenfalls beschränkt.

Ist gar keine Domäne gesetzt (frühe Initialisierung, Tool-Aufrufe außerhalb einer Sitzung), bleiben nur universelle Fähigkeiten — die strenge
Lesart von „eine domänenbeschränkte Fähigkeit braucht einen bekannten Domänenkontext“.

## LRU-Verdrängung

Bei `mcp.code_mode = true` (Standard) bleiben externe Tools im Skriptkatalog, bis sie deaktiviert werden oder die Sitzung endet. Ein langer
Tool-Index klappt zu einer Serverliste mit `search_tools` zusammen; das Aktivieren einer weiteren Fähigkeit verdrängt keine.

Bei `mcp.code_mode = false` gehen externe Tools als direkte Definitionen raus. Die aktive Menge hat eine weiche Obergrenze von vier
Laufzeit-Fähigkeiten: das Aktivieren einer fünften deaktiviert die **am längsten nicht genutzte**. Einen Leerlauf-Timer gibt es nicht.

### Geteilte und statische Server

Fähigkeiten können einen Server mit getrennten Tool-Filtern teilen. Das Deaktivieren einer entfernt ihre erfassten Tool-Namen und lässt einen
referenzierten Server aktiv. Überlappende Tool-Namen sind keine eigene Besitzgarantie je Tool.

Jeder `CapState` führt `server_tools: Vec<(String, Vec<String>)>` — die genaue Liste der Tool-Namen ohne Präfix, die *diese* Fähigkeit je Server
registriert hat. Verdrängung (und ausdrückliches `disable`) zählt Referenzen über die aktive Menge:

- **disable server = true** → der Server steht *nicht* in der statischen Rollenkonfiguration **und** keine andere aktive Fähigkeit verweist darauf.
  Er wird als deaktiviert markiert, sein Funktionscache geleert und die erfassten Tools abgemeldet. Dieser Weg garantiert kein sofortiges Beenden
  des Prozesses.
- **disable server = false** → eine andere aktive Fähigkeit verweist noch darauf **oder** er ist in der statischen Rollenkonfiguration deklariert.
  Nur die Tools **dieser** Fähigkeit verschwinden aus `TOOL_MAP`; der Server bleibt aktiv und läuft weiter.

Ein Server der statischen Rollenkonfiguration wird also durch Verdrängung oder `disable` **nie abgebaut** — `kill = !static_owned && refcount == 0`.
Die Fähigkeit hat nur einen Overlay-Filter und einige Tool-Map-Einträge zu einem Server beigetragen, den die Rolle schon besitzt; diese Tools
verschwinden, der Server bleibt aktiv.

Die Entscheidung fällt je Paar (Fähigkeit, Server) atomar unter einer Schreibsperre der Registry, Referenzzählungen sehen also nie einen Teilzustand.
Tap-Autoren können eine große Fähigkeit in fokussierte Teile aufteilen (`filesystem` + `filesystem-edit`, `memory` + `memory-knowledge`,
`codesearch` + `codesearch-structural` + `codesearch-graph`) und behalten Server, auf die andere Pakete verweisen — auch wenn alle auf dasselbe
MCP-Server-Binary zeigen.

### Was „zuletzt genutzt“ heißt

Im Direktmodus frischt der Dispatch nach der Aktivierung die Aktualität auf:

- Jede Ausführung, deren äußeres Dispatcher-Ergebnis `Ok(McpToolResult)` ist, prüft, ob das Tool aus einer Fähigkeit mit dynamischem Server stammt.
- Wenn ja, wird `last_used` des ersten passenden Fähigkeitseintrags auf `Instant::now()` gesetzt.
- Ein Fehler auf Tool-Ebene ist selbst ein `Ok(McpToolResult { is_error: true, ... })` und frischt also auf. Nur ein äußeres `Err` von Routing bzw.
  Ausführung überspringt das.

Das Auffrischen durchsucht die aktive Registry der Sitzung. Die Nutzung eines geteilten Servers trifft den ersten passenden Eintrag, nicht
unbedingt jede Fähigkeit darauf; rein statischer Dispatch aktualisiert diesen Haken der dynamischen Server nicht.

### Ablauf der Verdrängung

Kommt an der weichen Obergrenze eine neue Laufzeit-Aktivierung, entfernt die Registry den am längsten nicht genutzten Eintrag, leert sein
Overlay der statischen Server und deaktiviert seine erfassten Tools. Dann läuft die neue Aktivierung. Reine Abhängigkeits-Aktivierungen gehen
denselben Verdrängungsschritt. Das Deaktivieren deinstalliert keine Abhängigkeitspakete.

### Grenzen

- **Unter dem Deckel idempotent.** Billiges Nichtstun, bis alle `MAX_ACTIVE_CAPS`-Plätze belegt sind.
- **Eine Verdrängung je Aktivierung.** Passt zum Aufrufmuster (jede Aktivierung macht sich Platz); keine Schleife nötig.
- **Nur nach Bedarf.** Kein Hintergrund-Timer, kein Aufräumen im Leerlauf. Eine ungenutzte Fähigkeit bei 4/4 bleibt für immer aktiv — bis eine
  fünfte Aktivierung die LRU rauswirft.
- **Fehlertolerant.** Ein gescheitertes Deaktivieren eines Servers wird protokolliert, blockiert aber nicht die neue Aktivierung. Schlimmstenfalls
  verlässt die Fähigkeit die aktive Menge, während ein Server aktiv bleibt — besser, als die Aktivierung zu verweigern.
- **Statische Server sind geschützt.** Ein in der statischen Rollenkonfiguration deklarierter Server wird nie beendet, auch nicht bei Refcount 0 —
  nur die Overlay-Tools der Fähigkeit verschwinden aus `TOOL_MAP`.
- **Beim Start vorgeladene Fähigkeiten werden nicht verfolgt.** Was beim Start aus dem Agentenmanifest aufgelöst wird, geht in die wirksame
  Rollenkonfiguration ein und verhält sich wie ein gewöhnlicher MCP-Server. Die LRU-Registry regiert nur zur Laufzeit aktivierte.

## Betriebshinweise

- **Logs.** Automatische Aktivierung protokolliert auf `info` (`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`). Verdrängung auf
  `info` (`capability LRU evicted: 'X' (N server-tool-group(s) processed)`). Aufwärmen des Embedding-Modells und stille Übersprünge (auch wegen zu
  kurzer Absicht oder Domäne) auf `debug`.
- **Installiertes entdecken.** `capability(action="list")` zeigt alles in der aktuellen Domäne Verfügbare mit Aktiv-Markern.
  `capability(action="discover", intent="read project files")` ordnet Fähigkeiten der Domäne nach Auslöser-Ähnlichkeit, verwirft Werte bei oder unter
  0.2 und liefert bis zu 5. `discover` nutzt nur Embeddings — kein Schlüsselwort-Fallback, es gibt also einen Fehler, solange das Embedding-Modell
  lädt.
- **Skills können Fähigkeiten ziehen.** Von Skills deklarierte Fähigkeiten laden Server über ihren eigenen Referenzzähl-Weg außerhalb der
  Laufzeit-LRU. Siehe [Skills](15-skills.de.md#automatisches-laden-von-fähigkeiten).
- **Erzwingen beim Start.** `OCTOMIND_CAPABILITIES=project-read octomind run developer` aktiviert die genannten Fähigkeiten beim Sitzungsstart. Jeder
  kommagetrennte Eintrag muss ein installierter Fähigkeitsname oder ein unterstützter Tap-qualifizierter Verweis sein; es gibt keine unscharfe,
  Tool- oder Anbieternamen-Auflösung. Die Aktivierung durchläuft weiter Umgebungs- und Domänenprüfungen und im Direktmodus die LRU; Fehler werden
  protokolliert und übersprungen.
- **Hauptschalter.** `auto_capabilities = true` (Standard in `default.toml`) steuert den ganzen automatischen Weg; `false` schaltet ihn ab.
- **`MAX_ACTIVE_CAPS = 4`** ist eine Compile-Zeit-Konstante in `src/mcp/runtime/capability.rs`. Sie begrenzt nur im Direktmodus zur Laufzeit
  aktivierte Fähigkeiten; die genaue Toolzahl hängt weiter vom Schema jedes Live-Servers ab.
- **Erneute Aktivierung beim nächsten Treffer.** Verdrängte Fähigkeiten lassen sich sofort wieder aktivieren, wenn die nächste Nachricht oder ein
  `enable`-Aufruf sie verlangt. Die Verdrängung entfernt Aktivierungs- bzw. Tool-Zustand; die Embeddings der Auslöser bleiben gecacht.

## Gefühl für Token-Kosten

Im Direktmodus trägt jeder Zug Definitionen der aktiven Tools. Im Code-Modus fließen externe Tools in den `code`-Index ein, statt je Tool eine
Definition hinzuzufügen.

Vergleiche während der Sitzung Tools und Verbrauch:

```text
/mcp full
/usage
/info
```

Das zeigt verfügbare Tools und gemessenen Verbrauch; eine feste Token-Ersparnis einer Fähigkeit sagt es nicht voraus. Die weiche Grenze von vier
gilt für die zur Laufzeit aktivierten Fähigkeiten einer Sitzung im Direktmodus, nicht für alle Tools. Statische und per Skill geladene Server
können weitere Tools zeigen.

## Häufige Fragen

**Warum wurde nichts aktiviert?** Formuliere eine konkrete Anfrage, sieh dir die Debug-Werte an und prüfe Domäne und erforderliche
Umgebungsvariablen. Fast gleiche Treffer führen zur Enthaltung; nenne eine bekannte Fähigkeit, um sie ausdrücklich zu aktivieren. `discover` braucht
Embeddings; `list` und `enable` per Name brauchen keinen Ähnlichkeitswert.

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**Wie lade ich die Beispielfähigkeit vor?** Nach dem Registrieren des Taps oben:

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

Eine per Umgebung geladene Fähigkeit zählt nur im Direktmodus zur Laufzeit-LRU. Fähigkeiten aus dem Agentenmanifest werden statische Rollenserver.

## Wo du nachsiehst (Code-Karte)

| Thema | Datei |
|---------|------|
| Aktive Registry, Verdrängung, Bewertung, automatische Aktivierung | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| Auffrisch-Haken im Tool-Dispatch | [src/mcp/mod.rs](../../src/mcp/mod.rs) (um die Stelle `try_execute_tool_call`) |
| Aufrufstelle der automatischen Aktivierung | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| Server aktivieren / deaktivieren / abmelden | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| Filtererweiterung statischer Server | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| Domänenschranke | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`; [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| Embedding-Modell | [src/embeddings/mod.rs](../../src/embeddings/mod.rs) (`muvon/octomind-embed`, internes lokales Modell über octolib) |
| Parsen der Fähigkeits-TOML (`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`, `parse_capability_toml`, `list_all_capabilities` |
| Hauptschalter / Absichtsschranke | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs); [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Tap-Aufbau (Verzeichnis capabilities) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.de.md) |

## Siehe auch

- [Referenz der MCP-Tools](07-mcp-tools.de.md) — vollständige Referenz der eingebauten Tools.
- [Skills](15-skills.de.md) — Skills können automatisch zu ladende Fähigkeiten deklarieren.
- [Tap-System](../integration/04-tap-system.de.md) — wo Fähigkeiten auf der Disk liegen.
- [Rollen](06-roles.de.md) — Grundausstattung an Tools jeder Rolle vor der Aktivierung zur Laufzeit.
