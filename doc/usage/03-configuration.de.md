# Konfiguration: Modelle, Rollen und MCP in TOML

Konfiguriere Modelle, Rollen, Tools und Laufzeitgrenzen von Octomind in TOML, samt Dateiorten, Reihenfolge der Zusammenführung und
Überschreibungen. Diese Anleitung ist für Nutzer, die ihre eigene TOML-Konfiguration pflegen.

## Konfiguration anlegen und ansehen

Octomind legt die Standardkonfiguration automatisch an, wenn keine TOML existiert. Du kannst sie auch ausdrücklich anlegen oder ansehen:

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

Beim ersten interaktiven Start von `octomind` oder `octomind run` ohne Konfiguration bietet die Einrichtung vor dem Schreiben der Vorlage den Octomind-Hub,
deinen eigenen Anbieter oder Überspringen an. `octomind configure` ändert nur die Namen des Haupt- und Komprimierungsmodells und bewahrt Kommentare
und andere Einstellungen; Zugangsdaten liegen getrennt im Nutzer-`.env`. Wählst du deinen eigenen Anbieter, bietet es außerdem an, die Modelle von Besydr einzurichten, dem Programm, das die Arbeit des Agenten prüft, sofern Besydr installiert ist.

Die Standardvorlage ist aus `config-templates/default.toml` in das Binary eingebettet. Ältere Konfigurationen werden beim Laden automatisch
angehoben; eine Migration schreibt vor dem Ersetzen eine versionierte Sicherung neben das Original.

## Dateiorte

| Plattform | Datenverzeichnis | Hauptdatei |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

Im Datenverzeichnis liegen auch gespeicherte Sitzungen, Logs, Cache und Taps. Zwei Umgebungsvariablen verlegen Konfiguration und Zustand:

| Variable | Wirkung |
|----------|--------|
| `OCTOMIND_DATA_DIR` | Ersetzt das Plattform-Datenverzeichnis für Konfiguration und anderen dauerhaften Zustand |
| `OCTOMIND_CONFIG_PATH` | Wählt eine bestimmte Hauptdatei; ihr Elternverzeichnis wird zum Verzeichnis der Zusammenführung |

Setze für eine eigene dauerhafte Einrichtung das Datenverzeichnis vor dem Start von Octomind:

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

Um eine vorhandene andere Konfiguration zu laden, nutze ihren absoluten Pfad. Alle TOML-Dateien daneben werden mitgeladen:

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` verlegt keine Zugangsdaten: das Nutzer-`.env` bleibt unter `<data-dir>/config/`. Host-lokale Sockets und PID-Dateien nutzen
das Laufzeit- bzw. Temp-Verzeichnis des Systems, nicht `OCTOMIND_DATA_DIR`.

Bei eigenem Konfigurationspfad beschriftet `config --show` seine Ausgabe weiter mit dem Standardpfad, und `config --upgrade` zielt auf diesen.
Normales Laden migriert die gewählte eigene Datei automatisch.

## Grundeinstellungen

Die ausgelieferten Wurzeleinstellungen beginnen mit Folgendem. Ändere diese Schlüssel vor jedem TOML-Tabellenkopf; hänge sie nicht unter `[model]`.
`version` überlässt du dem Migrationssystem.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

Der Wert `default` ist das Tag, wenn `octomind run` keines bekommt. `assistant` ist der globale Assistenten-Agent aus dem eingebauten `muvon/tap`.
Eine gleichnamige lokale Rolle in `[[roles]]` hat Vorrang vor einem Tap-Agenten.

Themes auflisten und eines wählen:

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

Jedes Wurzelfeld und jede Prüfregel steht in der [Konfigurationsreferenz](../reference/03-config-reference.de.md).

## Modellprofile und Zwecke

Octomind selbst ruft ein Modell für zwei Dinge auf:

| Zweck | Konfiguration | Wofür |
|---------|---------------|----------|
| `main` | `[model]` | Das aktive Sitzungsgespräch und sein Cache-Keepalive |
| `compression` | `[compression.model]` | Entscheidungen und Zusammenfassungen der Gesprächskomprimierung |

`[model]` setzt jedes Feld, und die anderen Profile gehen davon aus:

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` und `[roles.model]` nehmen dieselben Felder als teilweise Überschreibungen; weggelassene Werte erben von `[model]`. Die
ausgelieferte Vorlage gibt der Komprimierung ein eigenes vollständiges Profil namens `octohub:auto`. Ein Plugin wie Besydr wählt seine Modelle in
seiner eigenen Konfiguration, nicht hier. Die zwei Modelle von Besydr sind standardmäßig `octohub:auto`, wofür eine Anmeldung am Hub nötig ist; wählst du deinen eigenen Anbieter, bietet `octomind configure` an, sie einzurichten.

Modellnamen müssen `provider:model` nutzen. In der interaktiven CLI gilt diese Rangfolge für den Modellnamen:

```text
runtime override > active role profile > tap model mapping > main [model]
```

Zum Beispiel nach Konfiguration der Zugangsdaten:

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

Das ändert den Modellnamen der Sitzung. Die Komprimierung behält ihr eigenes Profil; konfiguriere auch sie, wenn du den Octomind-Hub verlässt. Siehe
[KI-Anbieter](04-providers.de.md#eigene-schlüssel-mitbringen).

## Rollen und Tags

Ein Name wählt einen lokalen `[[roles]]`-Eintrag, sonst den gleichnamigen Tap-Agenten. Ein Tag eines Tap-Agenten ist `<namespace>` für den
Basis-Agent eines Namensraums (`developer`) oder `<namespace>:<variant>` für eine Variante eines privaten Taps (`acme:reviewer`);
`<namespace>:default` ist der Basis-Agent. Vollständige Beispiele, Profilvererbung und Tool-Berechtigungen stehen unter [Rollen](06-roles.de.md).

## MCP-Server

Die Standard-Registry deklariert drei eingebaute MCP-Server:

| Server | Tool-Gruppe |
|--------|------------|
| `core` | `recall`, wenn die Komprimierungs-attention oder ihre governance aktiv ist |
| `orchestration` | Tools tap, schedule und monitor |
| `runtime` | Verwaltung von MCP, Skills und Fähigkeiten |

Externe Server nutzen `http` oder `stdio`. Setze für stdio `PROJECT_MCP_COMMAND` auf den absoluten Pfad der installierten MCP-Server-Datei; dieses
Beispiel nimmt an, dass sie ohne Argumente MCP über stdio spricht. Füge nötige Argumente in `args` hinzu. Exportiere den Pfad in der Shell, die
Octomind startet (ersetze den Pfad durch deinen):

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

Speichere diese Definition als `mcp-project.toml` im Konfigurationsverzeichnis:

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Starte dann die passende Rolle und sieh dir den Server an:

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` passt auf exakte Rollennamen. Bei einem neu hinzugefügten Verweis ergänzt es auch eine Freigabe `project_tools:*`, wenn die Rolle eine
nicht leere Erlaubnisliste hat. Die Registrierung allein aktiviert keinen Server; nutze `auto_bind` oder `server_refs` einer Rolle. HTTP-Header-Werte
unterstützen `{{ENV:KEY}}`; ohne ausdrücklichen `Authorization`-Header kann der HTTP-Client die MCP Authorization Discovery nutzen. Die
HTTP-Einrichtung steht unter [MCP-Tools](07-mcp-tools.de.md) und in der [Konfigurationsreferenz](../reference/03-config-reference.de.md#mcp).

## Konfiguration in mehreren Dateien

Octomind führt jede `*.toml`-Datei im gewählten Konfigurationsverzeichnis zusammen:

1. `config.toml` lädt zuerst.
2. Andere normale TOML-Dateien laden alphabetisch.
3. Dateien namens `mcp-*.toml` laden zuletzt; `mcp.toml` ist eine normale Datei.
4. Tabellen werden rekursiv zusammengeführt, bei skalaren Werten ersetzt der spätere den früheren.
5. Arrays von Tabellen werden aneinandergehängt; Einträge mit gleichem `name` werden entdoppelt, der letzte bleibt.
6. Andere Arrays ersetzt der spätere Wert.

So wird eine Datei wie `mcp-project.toml` zur ausdrücklichen Überschreibung eines früher deklarierten gleichnamigen Servers. Der letzte gleichnamige
Array-Eintrag ersetzt den ganzen Eintrag, wiederhole also alle nötigen Server- bzw. Rollenfelder. Nur der wörtliche Dateiname `config.toml` hat
Vorrang, auch mit `OCTOMIND_CONFIG_PATH`.

Lege zum Beispiel diese teilweise Überschreibung in `settings.toml` neben `config.toml` und prüfe das Ergebnis:

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Einen laufenden Prozess neu laden (Unix)

Vergewissere dich vor dem Senden von SIGHUP, dass der laufende Prozess Octomind 0.80.2 oder neuer ist. Ältere Versionen können bei SIGHUP beenden.
Kannst du die laufende Version nicht bestätigen, sende das Signal nicht.

Sende nach dem Speichern der Dateien SIGHUP an den Octomind-Prozess:

```bash
kill -HUP <pid>
```

Bei SIGHUP lesen interaktives und Daemon-`octomind run`, `octomind acp` und `octomind server` das ursprüngliche
Konfigurationsverzeichnis in der üblichen Reihenfolge neu, mit den ursprünglichen `-c`-Überschreibungen. Das Neuladen legt keine Dateien an, migriert nicht und liest `.env` nicht neu. Lehnt der
Prozess ein Neuladen ab, meldet er den Grund auf stderr oder in den Dienst-Logs und behält die letzte akzeptierte Konfiguration. Korrigiere die
Dateien und sende erneut.
Geänderte Standard- und konfigurierte Rollenmodelle, neue oder geänderte Modellüberschreibungen in `[taps]` und neue oder geänderte ausdrückliche
Komprimierungsmodelle (`[compression.model]` `name`) müssen dieselbe lokale Zugangsprüfung wie eine neue Sitzung bestehen. Das Entfernen einer
Tap- oder ausdrücklichen Komprimierungsüberschreibung verlangt einen Neustart, weil das Modell, auf das dann zurückgefallen wird, von der beim Start
geladenen Agentendefinition abhängen kann.
Unveränderte Auswahlen werden bei der Übernahme nicht erneut geprüft, und kein Anbieter wird kontaktiert. Bei aufgeteilten Dateien schreibe alle
fertig, bevor du signalisierst.

Derselbe Prozess läuft weiter, bestehende Sitzungen und WebSocket-Verbindungen bleiben offen. Neue Sitzungen und die nächste Anfrage bzw. der nächste
Inbox-Zug nutzen akzeptierte Änderungen wie Modellstandards, Anfragegrenzen und konfigurierte Befehle. Laufende Züge behalten ihre Konfiguration.

Eine bestehende Sitzung zeigt beim Anwenden des Neuladens einen Hinweis, nicht beim Eintreffen des Signals. Die CLI schreibt ihn auf stderr; JSONL
und WebSocket senden einen `status`-Frame, ACP ein Update des Agentengedankens. Der Hinweis nennt das neue Modell, falls es sich geändert hat, oder
das behaltene Modell und den Grund, wenn die Sitzung nicht wechseln konnte. In der CLI wird diese Warnung gelb hervorgehoben, wenn Farbe an ist.

Bestehende Transkripte behalten ihre ursprünglichen System- und Willkommensnachrichten. Ausdrückliche Modellwahlen der Sitzung (auch `--model` und
`/model`) und von der Disk wiederhergestellte Modelle bleiben erhalten, ebenso WebSocket-`/loglevel`-Überschreibungen (auch über Rollenwechsel) und
die strukturierten Ausgabemodi von WebSocket und ACP. Kann ein neues Profil das JSON-Schema einer bestehenden Sitzung nicht durchsetzen oder
scheitert die Zugangsprüfung seines Ersatzmodells, behält die Sitzung ihr voriges Modell und die Anfrageeinstellungen und übernimmt die anderen
neu ladbaren Einstellungen. Ein späteres passendes Neuladen kann das Profil aktualisieren. WebSocket-Clients mit `commands_v1` bekommen das
aktualisierte Befehlsmenü bei der nächsten Sitzungsbindung, nicht beim Signal.

Starte neu, um Rollenzugehörigkeit oder Standardrolle, MCP-Servereinträge (inklusive URLs, Befehlen, Tools und Timeouts), rollenbezogene bzw.
globale Tool-Berechtigungen, den Code-Modus, Fähigkeitszuordnungen oder Auto-Freigaben oder attention/governance-Schalter mit Einfluss auf Tools zu
ändern. Sandbox, Plugin-Definitionen, Telemetrie, Quelle des eingebauten Taps, WebSocket-Adresse, erlaubte Origins und Verbindungs-Token sind
Starteinstellungen. Änderungen an `skills.auto_activation`, Webhook-Definitionen (`[[hooks]]`) oder `max_session_tokens_threshold` verlangen
ebenfalls einen Neustart; ein Neuladen mit einer dieser Änderungen wird ganz abgelehnt. Das Neuladen startet bestehende MCP-Verbindungen nicht neu
und baut ihre Tool-Karten nicht neu auf. Windows unterstützt dieses Signal nicht.

## Überschreibungen für Taps und Fähigkeiten

`[capabilities]` wählt eine Anbieterdatei in einem Tap. Hat eine Fähigkeit keine Überschreibung, ist ihr Anbietername `default`:

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` ändert nur den Modellnamen eines Tap-Agenten; der Rest des Hauptprofils bleibt geerbt, bis ein aktives Rollenprofil ihn überschreibt:

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

Diese Beispiele brauchen die gewählte Anbieterdatei der Fähigkeit in einem Tap und das gewählte Modell in Ollama. Wende eine der Überschreibungen auf
die bestehende Tabelle an und führe aus:

```bash
octomind run developer
```

Der eingebaute Tap und die Revision davon werden mit `[registry] tap` und `ref` gesetzt; siehe die [Konfigurationsreferenz](../reference/03-config-reference.de.md).

## Projektanweisungen und Vorlagenvariablen

Liegt `AGENTS.md` im Arbeitsverzeichnis, lädt Octomind ihren nicht leeren Inhalt als Projektanweisungen in eine neue Sitzung und erweitert dieselben
Platzhalter wie in den Rollentexten `system` und `welcome`.

Lege zum Beispiel diesen Text in die `AGENTS.md` deines Projekts:

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| Platzhalter | Wert |
|-------------|-------|
| `{{CWD}}` | Aktuelles Arbeitsverzeichnis |
| `{{ROLE}}` | Aktive Rolle oder `unknown`, wenn bei der Erweiterung keine übergeben wurde |
| `{{DATE}}` | Aktuelles Datum und Zeitzone |
| `{{SHELL}}` | Angaben zur aktuellen Shell |
| `{{OS}}` | Angaben zum Betriebssystem |
| `{{BINARIES}}` | Erkannte Entwicklungswerkzeuge |
| `{{GIT_STATUS}}` | Git-Status oder leerer String, wenn nicht verfügbar |
| `{{GIT_TREE}}` | Dateibaum des Projekts oder leerer String, wenn nicht verfügbar |
| `{{README}}` | Inhalt der README in der Wurzel oder leerer String |
| `{{SYSTEM}}` | Zusammengefasste Angaben zu Shell, OS, Verzeichnis und Tools |
| `{{CONTEXT}}` | Zusammengefasster Kontext aus README, Git-Status und Dateibaum |

Die Kontextwerte siehst du mit:

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars` meldet zusätzlich `{{HOME}}`, doch `{{HOME}}` wird in Rollenprompts und `AGENTS.md` nicht erweitert. Umgekehrt unterstützt die
Erweiterung von Rollenprompts `{{ROLE}}`, während der eigenständige Befehl `vars` keinen Wert einer aktiven Rolle listen kann.

## Fehlerbehebung

**Warum wird eine Änderung ignoriert?** Prüfe spätere Dateien im Zusammenführungsverzeichnis und ob der Schlüssel unter dem richtigen Tabellenkopf
steht. Prüfe nach der Änderung:

```bash
octomind config --validate
octomind config --show
```

**Warum verliert mein exportierter Schlüssel gegen einen anderen Wert?** Die Ladereihenfolge ist Shell-Umgebung, die `.env` des Nutzers unter
`<data-dir>/config/.env`, dann die `.env` im Arbeitsverzeichnis; jede spätere Datei überschreibt frühere Werte. Beispiele stehen unter
[KI-Anbieter](04-providers.de.md#vorrang-der-umgebungsdatei).

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md) — vollständige Feldreferenz
- [Umgebungsvariablen](../reference/04-environment-variables.de.md) — Laufzeit- und Zugangsvariablen
- [KI-Anbieter](04-providers.de.md) — Modell-Gateways und Anbieter-Einrichtung
- [Komprimierung](08-compression.de.md) — Verhalten und Konfiguration der Komprimierung
- [Besydr-Plugin](14-supervisor.de.md) — die Liste `plugins` und was Besydr für octomind tut
- [Workflows](09-workflows.de.md) — externe Workflow-Konfiguration
