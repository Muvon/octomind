# Migrationsanleitung: Octomind und seine Konfiguration aktualisieren

Nutze diese Anleitung beim Aktualisieren einer bestehenden Octomind-Installation oder beim Übertragen einer handgeschriebenen Konfiguration auf
das aktuelle Schema, Version 32. Sie behandelt Änderungen an Modell- und Tool-Konfiguration und die Wiederherstellung, wenn ein Upgrade nicht
geladen werden kann.

## Sichern und aktualisieren

Das Laden der Konfiguration kann die gewählte Datei anheben, bevor ein Befehlshandler läuft, auch bei `config --show` und `config --validate`.
Sichere zuerst das ganze Konfigurationsverzeichnis, damit Nachbardateien dabei sind. Unter Linux/macOS mit dem Standardort:

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

Wähle ein unbenutztes Sicherungsziel, wenn `.before-upgrade` schon existiert. Die registrierte Migrationskette hebt ältere Dateien auf Schema `35`
an; eine fehlende Version gilt als `0`. Sie legt vor dem atomaren Ersetzen der Datei eine Sicherung an und gibt deren Pfad aus. Sie wandelt nur
Felder um, die ihren Schritten gehören: ein angehobener Versionsstempel belegt nicht, dass eine historische Konfiguration jedes heute erforderliche
Feld hat.

Ändere `version` nicht, um eine Migration zu erzwingen oder zu überspringen. Schon aktuelle Dateien repariert `--upgrade` nicht.

### Ort der Konfigurationsdatei

| Einstellung | Was sie wählt |
|---|---|
| Standard unter Linux/macOS | `~/.local/share/octomind/config/config.toml` |
| Standard unter Windows | `octomind\config\config.toml` in Local AppData |
| `OCTOMIND_DATA_DIR` | Datenordner für Konfiguration, Sitzungen, Zugangsdaten, Logs und weiteren dauerhaften Zustand |
| `OCTOMIND_CONFIG_PATH` | Zu ladende und automatisch anzuhebende Datei; ihr Elternverzeichnis liefert die Nachbar-TOMLs |

Ältere Orte werden nicht durchsucht. Um eine woanders liegende Datei zu migrieren, setze ihren vollen Pfad. Liegt deine alte Datei zum Beispiel in
`~/.config/octomind/config.toml`:

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

Dieser Start hebt die gewählte Datei an, bevor die zusammengeführte Konfiguration geprüft wird. Der ausdrückliche Handler `config --upgrade` zielt auf
`<data-root>/config/config.toml`, auch wenn `OCTOMIND_CONFIG_PATH` eine andere Datei wählt; nutze für einen eigenen Pfad den Prüfbefehl oben. Das
nutzerweite `.env` bleibt unter `<data-root>/config/`.

### Eine monolithische Konfiguration aufteilen

Der Loader führt zuerst `config.toml` zusammen, dann andere `*.toml`-Dateien alphabetisch und zuletzt die `mcp-*.toml`-Dateien alphabetisch.
Tabellen werden rekursiv zusammengeführt; gleichnamige Einträge in Arrays wie `[[roles]]` und `[[mcp.servers]]` werden als Ganzes durch den
letzten Eintrag ersetzt. Skalare Arrays wie `server_refs` werden ersetzt.

Bewahre Sicherungen außerhalb dieses Verzeichnisses oder mit anderer Endung als `.toml` auf. Verschiebe vollständige Servereinträge in eine
Nachbardatei `mcp-servers.toml`, zum Beispiel:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

Das ersetzt jeden früheren Eintrag `runtime`. Die versionierte Upgrade-Kette läuft auf der gewählten Datei, nicht auf jeder Nachbardatei; prüfe auch
Overlays auf alte Schlüssel, doppelte Rollen und Servertypen.

## Modellprofil und Anbieterformat

Version `12` verschiebt den alten Wurzel-String des Modells und flache Generierungseinstellungen nach `[model]`. Dieses vollständige Beispiel behält
eine ausdrückliche Wahl von Anbieter und Modell:

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

Alle Modellnamen brauchen das Format `provider:model`. Octomind stellt Anfragen für zwei eigene Zwecke, das Hauptgespräch und die Komprimierung;
eine Rolle kann das Hauptprofil überschreiben:

| Profil | Zweck und Vererbung |
|---|---|
| `[model]` | Erforderliche vollständige Basis |
| `[roles.model]` | Teilweise Überschreibung für die Hauptanfragen dieser Rolle; weggelassene Felder erben vom Hauptprofil |
| `[compression.model]` | Komprimierungsentscheidungen und Zusammenfassungen; weggelassene Felder erben vom Hauptprofil |

Die Migration auf Version `12` benennt `[compression.decision]` in `[compression.model]` und seinen Schlüssel `model` in `name` um. Die darin
verschachtelten Modelleinstellungen des Supervisors in `[supervisor.model]` verschwanden mit dem Supervisor in Version 32; siehe
[Referenz zu Version 32](#version-32-supervisor-moved-to-a-plugin). Der migrierte Komprimierungsblock füllt fehlende Parameter aus der Vorlage;
prüfe diese ausdrücklichen Werte, falls sie Änderungen des Hauptprofils folgen sollten.

Um die Haupteinstellungen zu teilen und nur den Namen des Komprimierungsmodells zu überschreiben, ersetze den Block durch:

```toml
[compression.model]
name = "octohub:auto"
```

Tap-Zuordnungen und die Felder `model` von Workflow-Schritten bleiben Strings, keine Profiltabellen. Eine Tap-Überschreibung sieht so aus:

```toml
[taps]
"developer" = "octohub:auto"
```

Die ausgelieferten Haupt- und Komprimierungsprofile nutzen `octohub:auto`. Die Migration verlangt nicht, eine bewusste Modellwahl durch diesen
Standard zu ersetzen. Für das Standardmodell meldest du dich so an:

```bash
octomind login
```

Die Zugangsdaten je Anbieter stehen unter [Anbieter](../usage/04-providers.de.md).

### API-Schlüssel kommen nur aus der Umgebung

Anbieter-Zugangsdaten werden aus der Umgebung gelesen. Entferne alte Anbieterblöcke mit `api_key`, nachdem du die Zugangsdaten in die Umgebung
verschoben hast. `octomind login` speichert `OCTOHUB_API_KEY` im nutzerweiten `.env`; `config --api-key` meldet nur, dass Schlüssel in der
Konfigurationsdatei nicht unterstützt werden. Setze bei einem anderen Anbieter deinen Schlüssel ein:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Werte im Projekt-`.env` überschreiben das nutzerweite, das die Prozessumgebung überschreibt. Gewinnt ein alter Schlüssel weiter, siehe
[Häufige Probleme](01-common-issues.de.md#key-not-found).

## Rollenkonfiguration

Ersetze alte benannte Rollentabellen durch einen vollständigen Eintrag `[[roles]]`. Für eine lokale Rolle mit den eingebauten Servern:

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| Alte Einstellung | Was du jetzt tust |
|---|---|
| Benannte Tabellen wie `[developer]` | `[[roles]]` mit `name`, `system` und `welcome` nutzen |
| `enabled` der Rolle | Entfernen; definierte Rollen sind wählbar |
| `enable_layers` oder `workflow` der Rolle | Entfernen; für mehrstufige Orchestrierung die externe Workflow-CLI nutzen |
| Flache Modelleinstellungen der Rolle | Unterstützte Überschreibungen nach `[roles.model]` |
| `enabled` von MCP | Server mit `[roles.mcp].server_refs` wählen und Tools mit `allowed_tools` gewähren |

Starte die lokale Rolle oben mit:

```bash
octomind run developer
```

Die Wurzel `default` ist in der Vorlage `assistant` und gilt, wenn `run`, `acp` oder `server` kein Tag bekommen. Um deine neue lokale Rolle zum
Standard zu machen, setze dies vor jeden Tabellenkopf:

```toml
default = "developer"
```

## MCP-Konfiguration

Nutze ausdrückliche Servereinträge statt der alten Listen `[mcp].enabled` oder `providers`:

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

Jeder Server hat eigenen Typ, Timeout und Tool-Liste. Wähle statische Server über `server_refs` oder einen exakten `auto_bind`-Treffer. Ein leeres
`allowed_tools` der Rolle heißt keine Filterung; eine nicht leere Liste braucht passende Freigaben.

### Umzug der Laufzeit-Namensräume

Die heutigen eingebauten Tools sind auf drei Server verteilt:

| Server | Heutige Tools |
|---|---|
| `core` | `recall`, angekündigt, wenn die Komprimierungs-attention oder ihre governance aktiv ist |
| `runtime` | `mcp`, `skill`, `capability` |
| `orchestration` | `tap`, `schedule`, `monitor` |

Ein MCP-Tool `plan` gibt es nicht. Ein Plugin setzt den Plan, und `/plan` zeigt ihn. Ergänze fehlende Serverblöcke in einer handgeschriebenen
Konfiguration; in der Vorlage stehen sie schon:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

Das Beispiel der lokalen Rolle oben gewährt diese Server. Entferne Verweise und Freigaben für Server, die du nicht brauchst. Zum Delegieren gewähre
`orchestration:tap` ausdrücklich. Konfiguration v36 entfernt den mitgelieferten ACP-Wrapper; eigene `[[agents]]`-Einträge müssen manuell auf
Tap-Rollen migriert werden. Sieh dir die Tools in einer neuen Sitzung an:

```text
/mcp list
/plan
```

### Das Dateisystem ist extern; Prozessserver nutzen `stdio`

`filesystem` ist nicht eingebaut. Die Standardkonfiguration hat keinen Servereintrag dafür; die Tap- bzw. Fähigkeitskonfiguration kann einen externen
Server liefern. `server_refs` einer Rolle allein legt diesen Server nicht an.

Deklariert deine Konfiguration `filesystem` als `type = "builtin"`, entferne den Block, wenn dein gewählter Tap den Server liefert. Gehört dir die
Serverkonfiguration und ist `octofs` installiert, ersetze ihn durch:

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Nutze in `auto_bind` den exakten Rollennamen; für die lokale Rolle oben ändere ihn auf `["developer"]`. Automatisch gebundene Server bekommen auch
eine Platzhalter-Freigabe, wenn die Erlaubnisliste der Rolle nicht leer ist.

Der TOML-Servertyp ist `"stdio"`, nie `"stdin"`. Die Upgrade-Kette schreibt keine Servertypen um und ersetzt keine eingebauten
Dateisystem-Deklarationen. Zur statischen Rollenverdrahtung siehe [Häufige Probleme](01-common-issues.de.md#tool-not-found).

## Befehlskonfiguration

Lege vom Nutzer aufgerufene Befehle in `[[commands]]`. Dies ist der ausgelieferte Eintrag `reduce`; ersetze einen veralteten Eintrag, statt einen
zweiten mit gleichem Namen anzuhängen:

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` gibt es nicht mehr. Lösche alte Einträge: `octomind config --validate` meldet sie als unbekannte Schlüssel und endet mit 1. `command`
wählt einen ACP-Prozess und eine Rolle; Modell-, System-Prompt- und MCP-Einstellungen gehören zu dieser Rolle. Die Vorlage enthält die oben genutzte
Rolle `reduce`.

| Feld | Anforderung |
|---|---|
| `name`, `description`, `command` | Erforderliche Strings |
| `input_mode`, `output_mode`, `output_role` | Erforderlich; hier wird der gesamte Verlauf durch die Assistant-Ausgabe ersetzt |
| `workdir` | Optional; Standard `"."` |

Entferne die alten Felder `builtin`, `enabled`, `enable_tools`, `model` und `max_tokens`. Führe den Befehl in einer Sitzung aus mit:

```text
/run reduce
```

### Migration der Workflow-Konfiguration

`[[workflows]]` in der Hauptkonfiguration und `workflow`-Felder von Rollen sind nicht das aktuelle Workflow-Schema. Übertrage alte Definitionen mit
[Workflows](../usage/09-workflows.de.md) in eigenständige Dateien. Du kannst eine Datei aus der Shell mit `octomind workflow <file.toml>` ausführen oder
in einer Sitzung für Tap-Workflows `/workflow <name> <input>` nutzen. Hast du eine eigenständige Datei als `workflow.toml` im Projekt gespeichert:

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` prüft die Definition und gibt einen Plan aus, ohne Schritte auszuführen. Die Ausführung braucht nicht leeres stdin; `--format jsonl` gibt
Schrittergebnisse und Gesamtkosten auf stdout aus. Halte Workflow-Dateien außerhalb des Konfigurationsverzeichnisses, wo sonst jede `.toml` als
Konfiguration gälte.

## CLI- und Sitzungsbefehle

`octomind run` nimmt optional ein Tag, kein Nachrichtenargument. Um einen Einmalaufruf zu übertragen, pipe den Prompt:

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| Befehl oder Tool | Heutiges Verhalten |
|---|---|
| `/save` | Nicht unterstützt; Sitzungen speichern automatisch, auch beim normalen Beenden der CLI |
| `/skill` | Listet Skills; eine Zahl wählt eine Seite, `*` filtert, ein exakter Name schaltet die Aktivierung um |
| `/plan` | Nur-Lese-Anzeige des Plans eines Plugins; ohne Plugin kein Plan |
| `/done` | Erzwingt die Komprimierung an einer ausdrücklichen Aufgabengrenze |
| `/help` | Zeigt die Liste der Sitzungsbefehle |

Zum Erkunden und Ansehen:

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

Um einen Skill umzuschalten, ersetze `NAME` durch einen exakten Namen aus `/skill`:

```text
/skill NAME
```

Die vollständige Befehlsoberfläche steht unter [Sitzungsbefehle](../reference/02-session-commands.de.md).

## Häufige Fragen zum Upgrade

### Warum scheitert die Prüfung, bevor `--upgrade` läuft?

Die CLI lädt und prüft die Konfiguration, bevor sie den Befehl ausführt. Ungültiges TOML oder eine unpassende Nachbardatei kann sie dort stoppen.
Repariere die im Fehler genannte Datei, vergleiche die Pflichtfelder mit [der Vorlage](../../config-templates/default.toml) und versuche es erneut:

```bash
octomind config --validate
```

Eine bereits mit `35` gestempelte Datei wird nicht erneut migriert. Senke ihre Version nicht, um fehlende Felder zu reparieren; ergänze die Felder aus
der Vorlage in ihren richtigen Tabellen. Stelle insbesondere skalare Komprimierungsschlüssel vor die verschachtelten Köpfe
`[compression.attention]` oder `[compression.model]`.

### Warum hat eine Rolle oder ein Server Einstellungen verloren?

Ein späterer gleichnamiger Array-Eintrag ersetzt den ganzen früheren. Sieh dir alle Nachbar-`.toml`-Dateien an, besonders `mcp-*.toml`, und behalte den
vollständigen Rollen- bzw. Servereintrag, der Vorrang hat. Prüfe dann die geladene Konfiguration und eine neue Sitzung:

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### Wie stelle ich die vorige Konfiguration wieder her?

Nutze die vor dem Upgrade angelegte Verzeichniskopie. Unter Linux/macOS beende Sitzungen, die speichern könnten, schiebe das angehobene Verzeichnis
beiseite und kopiere die Sicherung zurück (wähle ein unbenutztes Ziel `.after-upgrade`):

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

Nutze bei einem eigenen Ort das gesicherte Verzeichnis. Startest du das aktuelle Binary mit der wiederhergestellten älteren Konfiguration, wird sie
erneut angehoben. Eine Konfiguration, die neuer als das unterstützte Schema des Binarys ist, wird abgelehnt; nutze ein passendes Binary oder die
zugehörige Sicherung, statt die Versionsnummer zu ändern.

## Migrationsreferenz für Komprimierung und Supervisor

Dies sind die Umwandlungen der registrierten Kette; du musst sie bei einer unterstützten älteren Hauptkonfiguration nicht von Hand anwenden:

| Zielversion | Umwandlung |
|---|---|
| `3` | Ergänzt `compression.analysis_findings_max_tokens` und die attention-Konfiguration, wenn sie fehlen |
| `4` | Ersetzt `compression.pressure_levels` durch `threshold` |
| `5` | Ergänzt fehlende Gate- und Plan-Einstellungen des Supervisors |
| `6` | Entfernt veraltete Einstellungen zu Komprimierungshinweisen |
| `7` | Entfernt veraltete Judges des Supervisors, Delegate-Gate, Detektor-Regler und Gate-/Plan-Budgeteinstellungen |
| `8` | Entfernt `compression.decision.ignore_cost` |
| `9` | Ergänzt `supervisor.condense.adaptive` (Vorlagenstandard `false`) |
| `10` | Entfernt beim Lernen `backend`, `store` und `retrieve`; das Lernen des Supervisors nutzt Dateien |
| `11` | Ergänzt `supervisor.learning.evolution.enabled` (Vorlagenstandard `false`) |
| `12` | Verschachtelt Modellprofile und entfernt eigene Modelleinstellungen der Supervisor-Teilsysteme |
| `18` | Ergänzt die Schwellen der Schattensteuerung von `supervisor.learning.evolution` (`min_samples`, `noise_margin`, `cost_allowance`, `cost_per_gain`, `max_trial_uses`) |
| `14`–`17`, `19` | Ausgemusterte Schritte zum Einfügen von Evaluationstabellen; vorhandene Altwerte übersetzt Version 22 |
| `20` | Ergänzt den Abschnitt zur Zeitkalibrierung |
| `21` | Ergänzt den optionalen Abschnitt hindsight |
| `22` | Verschiebt das Evaluations-Routing nach `[decision]`; verodert die sechs alten Supervisor-Schalter zu `decision.supervisor` |
| `27` | Ergänzt den optionalen Abschnitt advise |
| `32` | Entfernt `[supervisor]` und `[decision]`, verschiebt `max_identical_rounds` in die Wurzel, ergänzt den Besydr-Plugin-Eintrag; siehe unten |
| `35` | Schreibt die ausgemusterten Community-Tap-Tags auf die heutigen Agenten um (etwa `content:editor` zu `writer`) in `default`, den Schlüsseln von `[taps]`, `roles` von Plugins und `auto_bind` von MCP, in `config.toml` und in den anderen `.toml`-Dateien daneben; jedes andere Tag, auch eine Variante eines privaten Taps wie `acme:reviewer`, bleibt wie geschrieben. Je umgeschriebenem Tag wird eine Zeile ausgegeben. Außerdem entfernt es eine lokale Rolle `assistant`, die der alten Vorlage gleicht (eine geänderte bleibt, mit Hinweis, dass sie den Tap-Agenten verdeckt), und ergänzt `registry.tap` und `registry.ref` aus der Vorlage |

Version `22` bewahrt die alten Werte und Kommentare zu Modell, recall, Skills, Fähigkeiten und Komprimierung. Die alten Schalter authorizer,
condense, distill, plan, gate und evolution werden zu einem Flag `supervisor`: jeder wahre Schalter aktiviert die zulässigen
Supervisor-Entscheidungen und die Bewertung der Evolution. Fehlende erforderliche Flags kommen aus der Vorlage; fehlerhafte Werte und
widersprüchliche alte/neue Tabellen brechen das Upgrade vor jedem Schreiben ab. Nicht migrierte alte Tabellen an Grenzen von Einzeldatei,
Verzeichnis-Override oder Agentenmanifest werden abgelehnt. Ein leeres oder fehlendes `decision.model` schaltet das Routing ab; alle fünf
Booleans bleiben erforderlich, und unbekannte decision-Schlüssel werden abgelehnt.

Version `4` bewahrt eine vorhandene Schwelle; sonst nimmt sie die niedrigste alte Druckstufen-Schwelle oder den Vorlagenwert, wenn keine alte
existiert.

Die ausgelieferte Komprimierungsschwelle ist `120000` Token. Um die heutige Einstellung wiederherzustellen, ändere diesen Schlüssel in seiner
bestehenden Tabelle; dies ist ein Fragment, keine vollständige Konfiguration:

```toml
[compression]
threshold = 120000
```

### Version 32: der Supervisor wurde zum Plugin

Vor Version 32 hatte octomind einen eingebauten Supervisor: die Fertigstellungsprüfung, Tool-Autorisierung, aus Sitzungen gelernte Lehren, das
Verdichten langer Tool-Ausgaben, einen Planmanager und erzeugte Skills und Regeln. Dieser Code ist aus octomind verschwunden.
[Besydr](https://besydr.com/docs), ein eigenes Programm, erledigt das als Plugin. Das Upgrade auf Version 32 macht Folgendes mit `config.toml`:

| Änderung | Detail |
|---|---|
| `[supervisor]`, alle `[supervisor.*]`-Tabellen und `[decision]` werden entfernt | Octomind liest sie nicht mehr. |
| Die entfernten Tabellen werden gespeichert | Unverändert, samt Kommentaren, nach `besydr-carry/supervisor.toml` im Konfigurationsverzeichnis neben `config.toml`. Besydr liest die Datei einmal beim ersten Lauf und übernimmt die Einstellungen in seine eigene Konfigurationsdatei. Die Datei wird nur geschrieben, wenn die alte Konfiguration eine der zwei Tabellen hatte. Beim Upgrade wird eine Meldung mit dem Pfad ausgegeben. |
| `max_identical_rounds` zieht in die Wurzel | Der Wert von `supervisor.max_identical_rounds` bleibt; wiederholte Tool-Runden stoppt octomind weiter selbst. |
| Ein `plugins`-Eintrag namens `besydr` wird ergänzt | Außer ein Plugin dieses Namens steht schon da. Hattest du `supervisor.enabled = false`, bekommt der Eintrag `enabled = false`. |

Besydr installiert sich beim ersten Einsatz: wird das Programm `besydr` nicht gefunden, lädt octomind es aus dem signierten Release des Eintrags und
aktualisiert es nie von selbst. Früher gelernte Lehren importiert Besydr beim ersten Lauf. Der Befehl `/learning` kommt jetzt vom Plugin, und der
versteckte Befehl `octomind distill` ist weg. Der Befehl `octomind evaluate` ist entfernt. Octomind hat kein eigenes Evaluationsmodell; die
Bewertungen liefert Besydr.

Um octomind als schlichte Agentenschleife weiterzubetreiben, setze `enabled = false` am Eintrag `besydr` oder lösche ihn; siehe
[Plugins](../usage/14-supervisor.de.md) und [Konfigurationsreferenz](../reference/03-config-reference.de.md#plugins).

## Siehe auch

- [Häufige Probleme](01-common-issues.de.md) — Fehlerbehebung zu Zugangsdaten, MCP, Sitzungen und Transporten
- [Konfiguration](../usage/03-configuration.de.md) — Aufbau und Zusammenführung der Konfiguration
- [Konfigurationsreferenz](../reference/03-config-reference.de.md) — heutige Felder und Standards
- [MCP-Tools](../usage/07-mcp-tools.de.md) — Server und Tool-Zugriff konfigurieren
- [Workflows](../usage/09-workflows.de.md) — eigenständige Workflow-Definitionen
