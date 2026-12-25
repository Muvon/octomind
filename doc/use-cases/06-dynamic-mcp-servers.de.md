# Dynamische MCP-Server: MCP-Server zur Laufzeit hinzufügen

Verbinde und verwalte mit dem eingebauten Tool `mcp` MCP-Toolserver in laufenden Sitzungen, wenn du mitten in der Aufgabe weitere Tools
brauchst. Diese Anleitung ist für alle, die entscheiden wollen, welche Verbindungen sie für künftige Sitzungen behalten.

## Loslegen

Das Tool `mcp` liegt im eingebauten MCP-Server `runtime`. Deine Rolle muss diesen Server enthalten und `runtime:mcp` oder `runtime:*` erlauben; die
Aus dem eingebauten Tap hat es der Agent `octomind`; der Standard-Agent `assistant` hat es nicht.

```bash
octomind run octomind
```

Bitte die KI, ihre Server anzusehen, bevor du einen hinzufügst:

```text
List your MCP servers and tell me which are enabled.
```

Die KI ruft `mcp` mit diesem JSON-Argumentobjekt auf. Die JSON-Beispiele unten sind Tool-Argumente, keine Shell- oder Slash-Befehle.

```json
{
  "action": "list"
}
```

Das Ergebnis trennt `Configured servers:` von `Dynamic servers:`. Zeilen konfigurierter Server enthalten einen Servertyp und ein Etikett `active`;
dynamische zeigen aktiviert bzw. deaktiviert. Beide enthalten den gespeicherten Tool-Filter und die Persistenzmarke. Das Etikett `active` der
Konfigurierten ist keine Live-Gesundheitsprüfung; nutze `/mcp health` zur Diagnose. Das tatsächliche Inventar hängt von Rolle, Taps und
Konfiguration ab.

## Einen Server verbinden

`add` registriert einen Server ohne zu verbinden; `enable` verbindet, entdeckt seine Tools und macht sie der KI verfügbar. Dynamische
Registrierungen gehören zur aktuellen Sitzung.

### Stdio-Server (lokale Tools)

Ist `octocode` installiert und im PATH des Octomind-Prozesses, bitte:

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

Die zugehörigen `mcp`-Aufrufe sind:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

Das nutzt die Startargumente von Octocode aus der Standardvorlage. Nimm keine feste Zahl oder Menge von Tools an: nutze die von `enable` gelieferten
Namen oder sieh dir `/mcp list` an.

`timeout_seconds` ist optional und standardmäßig **30**. Bei Tool-Aufrufen ist es eine Leerlauf-Frist, die sich bei MCP-Fortschritt zurücksetzt.
Erhöhe sie nur, wenn ein Server weder Fortschritt melden noch für begrenzte lange Arbeit eine Task liefern kann.

### HTTP-Server

Für einen MCP-Server, den du schon unter `http://localhost:3000/mcp` betreibst, nutze diese Argumente. Ersetze die URL durch den echten MCP-Endpunkt
deines Servers; eine gewöhnliche REST-API-URL reicht nicht.

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

Das dynamische Tool akzeptiert weder `headers` noch `env` noch `cwd`. Braucht der Server eigene Werte dafür, definiere ihn stattdessen in TOML.
Lege zum Beispiel dies in eine `.toml`-Datei des Konfigurationsverzeichnisses und starte mit der passenden Rolle neu. Stelle `MY_MCP_TOKEN` vor dem
Start von Octomind in der Umgebung bereit.

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` passt exakt auf den vollen Rollennamen. Zur statischen Serverkonfiguration siehe die
[Konfigurationsreferenz](../reference/03-config-reference.de.md).

### Tool-Filter

Übergib den gewünschten Filter an `enable` mit echten Namen aus dem Inventar des Servers. Meldet er zum Beispiel `semantic_search`, zeigt dies nur
dieses Tool:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

Ein nachgestelltes `*` passt auf ein Namenspräfix; `tools: []` zeigt das ganze Inventar. Jedes `enable` kommt zu den schon offengelegten Tools hinzu; um die Menge zu verkleinern,
mach zuerst `disable` für den Server:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

Der heutige dynamische Verbindungsweg wendet den an `enable` übergebenen Filter an. Ein bei `add` übergebenes `tools` wird in der Serverkonfiguration
gespeichert, aber von dynamischem `enable` nicht von selbst angewendet. Auch wird ein `enable`-Filter nicht in die gespeicherte Konfiguration
zurückgeschrieben: `persist` speichert die registrierte Konfiguration, nicht den temporären Filter. Für eine dauerhafte Beschränkung gib `tools`
schon beim Registrieren mit und denselben Filter an `enable`. Nutze zum Beispiel dieses `add` anstelle des unbeschränkten oben:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

Prüfe nach dem Speichern das Inventar der nächsten Sitzung.

## Einen Server speichern oder trennen

Erweist sich ein Server als nützlich, speichere ihn:

```json
{
  "action": "persist",
  "name": "octocode"
}
```

Das schreibt `mcp-octocode.toml` ins Konfigurationsverzeichnis von Octomind. Es funktioniert auch für aus der Konfiguration geladene Server.

| Zustand beim Speichern | Gespeichertes `auto_bind` |
|---|---|
| Aktiviert, mit aktueller Rolle | Der exakte Name der aktuellen Rolle |
| Deaktiviert | Geleert; ausdrückliche `server_refs` einer Rolle können den Server trotzdem wählen |

Das Konfigurationsverzeichnis ist `~/.local/share/octomind/config` unter macOS/Linux und `%LOCALAPPDATA%/octomind/config` unter Windows. Ist
`OCTOMIND_DATA_DIR` gesetzt, ist es `$OCTOMIND_DATA_DIR/config`. `persist` schreibt immer dorthin, auch wenn `OCTOMIND_CONFIG_PATH` den Start ein
anderes Verzeichnis laden lässt. Nutze beim Testen der Persistenz das normale Datenverzeichnis:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

Gespeicherte Dateien `mcp-*.toml` laden nach den gewöhnlichen Konfigurationsdateien und überschreiben gleichnamige Server. Das Deaktivieren betrifft
nur die aktuell geladenen Tools; die gespeicherte Konfiguration ändert es nicht:

```json
{
  "action": "disable",
  "name": "octocode"
}
```

Um den Server nicht mehr zu nutzen und die gespeicherte Überschreibung zu entfernen, rufe diese getrennt auf:

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` löscht nur `mcp-octocode.toml`; es trennt den Live-Server nicht und entfernt keine Deklarationen aus anderen Konfigurationsdateien.
`remove` meldet einen dynamischen Eintrag ab und räumt seinen Prozess auf, löscht aber keine gespeicherte TOML.

## Häufige Fragen

**Warum kann ich `/mcp add` nicht tippen?** Das Tool `mcp` verwaltet Server. Der Befehl `/mcp` für Menschen sieht sie nur an und unterstützt nur
`info` (Standard), `list`, `full`, `health`, `dump` und `validate`:

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**Warum scheiterte das Aktivieren oder zeigte es keine Tools?** Prüfe bei stdio Programm und Argumente, bei HTTP den echten MCP-Endpunkt und die
Authentifizierung. Nutze `/mcp health` und `/mcp full` und vergleiche Filterstrings mit den gelieferten Tool-Namen. Fehlt `mcp` selbst, prüfe
`server_refs` und `allowed_tools` der Rolle auf `runtime`-Zugriff. Ein Tap-Agent braucht die
Fähigkeit `runtime`.

**Warum war der Server in der nächsten Sitzung wieder da?** `disable` und `remove` ändern die gespeicherte Konfiguration nicht. Entferne die
gespeicherte Überschreibung mit `unpersist` und suche nach weiteren Deklarationen oder ausdrücklichen Rollenverweisen.

## Referenz zur MCP-Verwaltung

| Aktion | Argumente neben `action` | Wirkung |
|---|---|---|
| `list` | Keine | Konfigurierte und dynamische Server mit Status zeigen |
| `add` | `name`, `server_type`; `command` bei stdio, `url` bei HTTP | Ohne Verbinden registrieren; optional `args`, `tools`, `timeout_seconds` |
| `enable` | `name`, optional `tools` | Verbinden und entdeckte Tools mit dem Filter aktivieren |
| `disable` | `name` | Tools deaktivieren, Registrierung behalten |
| `remove` | `name` | Dynamische Registrierung entfernen; keine Konfigurationsdateien ändern |
| `persist` | `name` | Registrierte Konfiguration speichern, `auto_bind` setzen oder leeren |
| `unpersist` | `name` | Die zugehörige Überschreibung `mcp-<name>.toml` löschen |

Um während einer Sitzung Agenten anzulegen, nutze `tap` mit `action="create"`; zu Einrichtung und Ausführung siehe
[Delegation an mehrere Agenten](05-multi-agent-delegation.de.md).

Implementierung: [Verwaltung der Laufzeitserver](../../src/mcp/runtime/dynamic.rs), [Tool-Inventar und Filterung](../../src/mcp/server.rs) und
[Rollen-/Serverauswahl](../../src/config/mcp.rs).

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Delegation an mehrere Agenten](05-multi-agent-delegation.de.md)
