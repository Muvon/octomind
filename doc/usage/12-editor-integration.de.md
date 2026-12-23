# Editor-Integration: Neovim, Zed und JetBrains über ACP

Mit dieser Anleitung verbindest du einen ACP-fähigen Editor oder Client wie Neovim, Zed oder JetBrains mit Octomind als Coding-Agenten. Sie
behandelt den Startbefehl, den Sitzungsaufbau, MCP-Einspeisung, unterstützte Prompt-Inhalte und Fehlerbehebung.

## Loslegen

| Editor | So startet er ACP-Agenten | Abschnitt |
|--------|----------------------------|---------|
| Neovim | Vom Plugin konfigurierter Unterprozess | [Neovim](#neovim) |
| Zed | Nativer externer ACP-Agent | [Zed](#zed) |
| JetBrains-IDEs | Externer ACP-Agent im AI Assistant | [JetBrains-IDEs](#jetbrains-ides) |

Octomind läuft als ACP-Agent über stdio mit JSON-RPC:

```bash
octomind acp assistant
```

Konfiguriere deinen Client mit dem Programm `octomind` und den Argumenten `acp`, `assistant`. Der Editor startet das als Unterprozess und
kommuniziert per JSON-RPC über stdio. Normales ACP-Tracing geht in Dateien im Unterverzeichnis `logs/` des Datenverzeichnisses. Halte stdout für
JSON-RPC frei; prüfe Exit-Status und stderr auf Fehler vor der Initialisierung des ACP-Loggings.

Die positionale Rolle bzw. das Tag ist optional. Ohne Angabe nutzt der Agent die Standardrolle deiner Konfiguration (ausgeliefert `assistant`).
`TAG` kann sein:

- ein **lokaler Rollenname** deiner Konfiguration oder
- ein **Tap-Agent** mit seinem Tag: `<namespace>` für den Basis-Agenten eines Namensraums (z. B. `developer`) oder `<namespace>:<variant>` für eine Variante eines privaten Taps (z. B. `acme:reviewer`).

Eine gleichnamige lokale Rolle hat Vorrang vor einem Tap-Agenten. `<namespace>:default` ist der Basis-Agent `<namespace>`.

Für eine Tap-Rolle starte:

```bash
octomind acp developer
```

Ohne Tag gilt das `default` der Konfiguration, also `assistant`. Namen von Tap-Agenten müssen aus installierten bzw. geholten Manifesten auflösbar
sein. Der eingebaute Standard-Tap ist `muvon/tap`.

Jede ACP-Sitzung startet außerdem einen Inbox-Monitor im Hintergrund. Er verarbeitet intern eingereihte Zeitpläne, Monitore, Tap-Läufe,
abgekoppelte Jobs, Skills, Guardrail-Feedback und Ergebnisse von Hintergrundagenten, ohne auf einen Nutzerprompt zu warten; diese kommen im Editor
als Nachrichtenstücke der Nutzerseite an. ACP startet nicht die Listener für `octomind send` oder Webhooks, die `octomind run` gehören.

## Den Startbefehl konfigurieren

| Flag | Beschreibung |
|------|-------------|
| `TAG` | Agentenname (z. B. `developer`) oder lokaler Rollenname. Weglassen für den Standard. |
| `--readonly` | Nur Tools mit wahrer MCP-Annotation `readOnlyHint` anbieten und ausführen. Ein Tool ohne Hinweis gilt als verändernd, die Sitzung hat also keine Shell und kann nicht delegieren. Der Modus ist für die Sitzung fest und wird beim Fortsetzen wiederhergestellt. Er beschränkt die Tools, die das Modell aufrufen kann; von dir konfigurierte Skripte (`validate` von Skills, Guardrail-Skripte, Hooks) laufen weiter. |
| `--name`, `-n` | Gewünschter Sitzungsname für die nächste `new_session`-Anfrage |
| `--resume`, `-r` | Beim nächsten `new_session` eine bestimmte Sitzung per Name fortsetzen |
| `--resume-recent` | Die neueste Sitzung des aktuellen Arbeitsverzeichnisses fortsetzen |
| `--model`, `-m` | Den Modellnamen für Sitzungen dieses Agents überschreiben (Laufzeit > Rolle > Tap > `[model]`) |
| `--sandbox` | Die Plattform-Sandbox mit dem Startverzeichnis anwenden; siehe Konfigurationsreferenz |

Für eine benannte Sitzung oder ein Fortsetzungsziel gib die Flags in der Argumentliste des Editors an:

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

Um das Modell zu überschreiben oder eine Sandbox zu verlangen:

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`, `--resume` und `--resume-recent` verbraucht die erste `session/new`-Anfrage. Modelloptionen gelten für Sitzungen, die während der
Lebensdauer des ACP-Prozesses angelegt oder geladen werden. Starte den Prozess im Projektverzeichnis; `session/new` liefert außerdem ein
Arbeitsverzeichnis der Sitzung.

Konfigurationsformate von Editor-Plugins sind in diesem Repository nicht implementiert. Nutze in der Einrichtung externer Agenten deines Clients das
obige Programm und die Argumentliste; die Protokollbeispiele unten definieren die Octomind-Seite der Verbindung.

## Neovim

> Die Ausschnitte für die Editorseite sind veranschaulichend. Die Konfigurationsform von Plugins ändert sich; prüfe die aktuelle Doku des jeweiligen Plugins.

### CodeCompanion.nvim

CodeCompanion bringt keinen eingebauten `octomind`-Adapter mit, du konfigurierst Octomind also als eigenen ACP-Adapter. Passe ihn an deine
installierte Version von CodeCompanion an.

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

Um einen anderen Tap-Agenten zu wählen, ersetze `assistant` durch seinen Namen, etwa `developer`; `{ "acp" }` nutzt den Standard `assistant`.

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed unterstützt ACP nativ und konfiguriert externe ACP-Agenten unter `agent_servers`; ein eigener Agenteneintrag braucht `"type": "custom"` plus
`command`, `args` und `env`. Füge in deine `settings.json` von Zed ein:

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

Ersetze `assistant` durch einen anderen Agentennamen wie `developer` oder lasse das zweite Argument weg, um den konfigurierten Standard zu nutzen.
Das maßgebliche Schema steht in Zeds Doku zu externen Agenten.

## JetBrains-IDEs

Unterstützt über das Plugin AI Assistant. Konfiguriere einen externen ACP-Agenten:

1. Öffne **Settings > Tools > AI Assistant**
2. Füge einen externen Agenten hinzu
3. Setze den Befehl: `octomind acp assistant` (ersetze `assistant` durch einen anderen Agentennamen wie `developer` oder lasse ihn für den Standard weg)

Das maßgebliche Schema steht in der JetBrains-Doku zu externen Agenten des AI Assistant.

## Sitzungen anlegen und fortsetzen

Ein ACP-Client initialisiert die Verbindung und legt dann eine Sitzung an. Diese JSON-RPC-Anfragen gehen als getrennte Zeilen raus; warte vor der
nächsten auf jede Antwort. Ersetze `/absolute/project` durch deinen Projektpfad:

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

Nutze die gelieferte `sessionId` für weitere Anfragen; `session-id-from-new` unten meint diesen Wert:

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

Der Agent kündigt `loadSession` an. Ein Client kann eine gespeicherte ID direkt wiederherstellen:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## Einspeisung von MCP-Servern

Editoren können über die ACP-Anfragen `session/new` und `session/load` zusätzliche MCP-Server in die Octomind-Sitzung einspeisen. Verhalten:

- **Je Sitzung**: eingespeiste Server werden in einen Konfigurations-Snapshot der Sitzung eingefügt und nur für diese den `server_refs` der Rolle hinzugefügt. Deine Basiskonfiguration wird nie geändert.
- **Unterstützte Transporte**: nur `stdio` und `HTTP`. Der Agent kündigt bei der Initialisierung HTTP-MCP an (`mcp_capabilities.http = true`), Clients bieten also HTTP-Server an.
- **Nicht unterstützt**: `SSE` und unbekannte Transporte werden übersprungen (protokolliert, nicht verbunden).
- **Timeout**: eingespeiste Server nutzen 30 Sekunden je Operation; Tool-Fortschritt setzt die Leerlauf-Frist zurück, mit absolutem Deckel beim 20-Fachen.
- **Zugangsdaten**: der heutige Konverter kopiert stdio-command/args und HTTP-Name/URL, ignoriert aber ACP-stdio-`env`-Einträge und HTTP-`headers`. Konfiguriere Zugangsdaten in der Octomind-Konfiguration oder der Umgebung des Elternprozesses.
- **Namenskollisionen**: ein vorhandener Konfigurationsserver hat Vorrang; die Einspeisung ersetzt keinen gleichnamigen. Die Tool-Filter der Rolle gelten weiter, ein Serververweis allein garantiert also keine sichtbaren Tools.

Für einen lokalen HTTP-Server, der schon auf Port 3000 hört:

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

Sieh dir die Tools mit `/mcp full` an. Beispiele für authentifizierte TOML-Server stehen unter [MCP-Tools](07-mcp-tools.de.md).

## Dateien, Bilder und Video anhängen

ACP akzeptiert Textblöcke, eingebettete Textressourcen (per @ erwähnte Dateien), lokale Datei-Links, Inline-Bilder in Base64 und eingebettete
Blob-Ressourcen, deren MIME-Typ mit `video/` beginnt. Alle Bilder und Videos eines Prompts werden angehängt. Audio und andere Blobs bleiben nicht
unterstützt.

Eingebetteter Text kommt als eingezäunter, mit seiner URI beschrifteter Block, in Reihenfolge mit dem umgebenden Prompt-Text:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

Ein Ressourcenlink wird nur dann als UTF-8-Text gelesen, wenn sein aufgelöster Pfad im Arbeitsverzeichnis der Sitzung liegt:

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

Links außerhalb (auch per Symlink-Ausbruch), entfernte Links, fehlende Dateien, Verzeichnisse und ungültiges UTF-8 ergeben eine kurze Notiz im
Prompt. Octomind holt keine entfernten Ressourcenlinks. Eingebetteter und verlinkter Text teilen den Token-Deckel je Prompt, den Tool-Ergebnisse
bekommen, `mcp_response_tokens_threshold` (Standard `20000`). Text darüber wird mit Hinweis abgeschnitten.

Als konkretes Bildbeispiel hängt dieser JSON-RPC-Prompt ein PNG von einem Pixel an:

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

Für Video baue einen Ressourcenblock mit den Base64-Bytes deiner Datei:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

Ersetze `BASE64_VIDEO_BYTES` durch kodierte Videodaten und setze den Block zusammen mit Text in `session/prompt.params.prompt`. Die URI beschriftet die
Ressource; der Handler verbraucht `blob`. Das gewählte Modell muss die gesendeten Medien unterstützen.

## Verfügbare Slash-Befehle

Der ACP-Agent kündigt derzeit während der Sitzung **26 Befehlsnamen** an. Die Namen gehen **ohne führendes `/`** raus — der Client stellt es beim
Anzeigen voran:

`help`, `role`, `model`, `done`, `info`, `clear`, `copy`, `context`, `list`, `session`, `run`, `workflow`, `mcp`, `plan`, `prompt`, `image`, `video`,
`loglevel`, `report`, `skill`, `effort`, `schedule`, `agents`, `usage`, `login`, `exit`

Hinweise:

- Das Menü lässt einige registrierte Befehle aus und enthält zwei nicht unterstützte Namen. Befehle wie `/share`, `/analyze`, `/rename`, `/reply` und `/status` werden über ACP nicht angekündigt. `/reply` läuft getippt trotzdem, liefert aber das Zitat als JSON-Text, statt das Eingabefeld zu füllen.
- `/done` wird in ACP besonders behandelt: es komprimiert das Gespräch und meldet das Ergebnis. Mit nachfolgenden Anweisungen (`/done <instructions>`) komprimiert der Agent zuerst, sendet den Komprimierungsstatus und verarbeitet dann die Anweisungen als normalen Prompt.
- Zwei angekündigte Namen sind nicht an den gemeinsamen Dispatcher angeschlossen: `session` und `agents`. ACP meldet sie beim Aufruf als nicht unterstützt. Nutze ACP `session/new`/`session/load` für die Sitzungsverwaltung und `/status agents` für Aktivität.
- `/workflow` führt Tap-Workflows per Name aus: `/workflow` ohne Argument listet sie, `/workflow <name>` zeigt eine Definition, ohne zu laufen, und `/workflow <name> <input>` führt ihn aus und liefert Ausgabe und Kosten. Workflow-Dateien auf der Disk laufen weiter über die CLI `octomind workflow`.
- `/effort` akzeptiert `low`, `medium`, `high`, `xhigh` oder `max` (der angekündigte Eingabehinweis zeigt nur die ersten drei).
- Editoren mit beliebiger Slash-Eingabe können andere registrierte Befehle senden, auch wenn sie nicht im Menü stehen; unbekannte Slash-Befehle bekommen eine Antwort „nicht unterstützt“, statt das Modell zu erreichen.

Für Clients mit beliebiger Slash-Eingabe:

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

Die angekündigte Beschreibung von `/done` erwähnt Auto-Commit, doch ihr Handler komprimiert das Gespräch (und startet mit einem aus Sitzungen
lernenden Plugin die Extraktion von Lehren); er committet keine Änderungen. `/done` mit nachfolgenden Anweisungen gibt es nur auf dem Prompt-Weg.

### Befehle programmatisch ausführen

Über das Slash-Menü hinaus können Clients Befehle programmatisch über die ACP-Erweiterungsmethode `_octomind/command` aufrufen. Die Anfrage trägt
`{ session_id, command, args }`, die Antwort liefert `{ success, output, error }` mit strukturierter JSON-Ausgabe. Der Wert `command` muss den
führenden Schrägstrich enthalten:

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

Prüfe `output.command_type` und die befehlseigenen Daten neben dem äußeren `success`: ein behandelter Befehl kann in seiner strukturierten Ausgabe
einen Fehler melden. Die Erweiterungsmethode wendet das Folgeverhalten `/done <instructions>` des Prompt-Wegs nicht an.

## Kosten- und Nutzungsberichte

Während eine Sitzung läuft, sendet der Agent eine Meldung `SessionInfoUpdate` mit einer Nutzlast `_meta["octomind.usage"]` an der Sitzungsmeldung,
mit `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens` und `reasoning_tokens`. Clients, die
`_meta` durchreichen, können Kosten und Token-Verbrauch live zeigen. Der Nutzungsblock hat diese Form (Werte beispielhaft):

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## Tool-Auswahl der Rolle

Die gewählte Rolle steuert angeforderte MCP-Server und Tool-Filter; das ist Konfiguration, keine eigenständige Sicherheitsgrenze. Definiere lokale
Rollen mit `[[roles]]` und exakten `name`-Werten. Zur Konfiguration siehe [Rollen](06-roles.de.md) und zu Prozessbeschränkungen die
[Konfigurationsreferenz](../reference/03-config-reference.de.md#einstellungen-auf-oberster-ebene).

## Fehlerbehebung

**Agent nicht gefunden:** Stelle sicher, dass der Editor das Programm findet und dass sich die gewünschte Rolle auflösen lässt. Prüfe die Verfügbarkeit der CLI:

```bash
command -v octomind
octomind acp --help
```

**Keine Antwort / hängt:**

- Für das ausgelieferte Profil `octohub:auto`: führe `octomind login` aus; sorge bei einem direkten Anbietermodell dafür, dass dessen Variable den Editor-Prozess erreicht
- Der Editor muss vielleicht die Shell-Umgebung erben
- Prüfe `~/.local/share/octomind/logs/acp-debug.log` auf Laufzeitfehler

**Tools nicht verfügbar:**

- Prüfe, ob die Rolle korrekte `server_refs` und `allowed_tools` hat
- Sieh in `~/.local/share/octomind/logs/acp-errors.jsonl` nach strukturierten Fehlerdetails

**Der Agent startet gar nicht:**

- Fehler bei der Initialisierung von ACP-Tracing bzw. Fehlersenke nutzen `acp-init-errors.log`. Frühere Konfigurations- oder Rollenfehler können noch auf stderr landen; erfasse Exit-Status und stderr des Kindes im Client.

Die Pfade oben sind die Standards unter macOS/Linux. Windows nutzt `%LOCALAPPDATA%/octomind/logs/`; `OCTOMIND_DATA_DIR` verlegt den ganzen
Datenbaum. Für eine Shell mit Standardort:

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**Warum wartet eine Anfrage, während ein Hintergrundergebnis verarbeitet wird?** Prompts, Erweiterungsbefehle und Inbox-Arbeit teilen sich Sperren je
Sitzung. Sie laufen je Sitzung nacheinander.

## Quellenverweise

- [Start-Flags](../../src/commands/acp.rs)
- [Sitzungen, Prompt-Inhalt, Menü und MCP-Einspeisung](../../src/acp/agent.rs)
- [Befehlserweiterung](../../src/acp/commands.rs)
- [Initialisierung des Loggings](../../src/acp/mod.rs)
- [Datenpfade](../../src/directories.rs)

## Siehe auch

- [ACP-Protokoll](../integration/02-acp-protocol.de.md) — vollständiger Handshake, Fähigkeiten und Sitzungslebenszyklus
- [WebSocket-Server](../integration/01-websocket-server.de.md) — alternativer Integrationstransport
- [CLI-Referenz](../reference/01-cli-reference.de.md) — vollständige Referenz zu Befehlen und Flags von `octomind`
- [Sitzungsbefehle](../reference/02-session-commands.de.md) — alle interaktiven Sitzungsbefehle
