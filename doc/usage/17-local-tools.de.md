# Lokale Tools: Projektskripte zu MCP-Tools machen

Mit lokalen Tools bietest du Projektskripte als MCP-Aktionen an, ohne eine MCP-Serverkonfiguration, samt Skript-Headern, Ein- und
Ausgaben. Die Anleitung behandelt auch die Entdeckung und den Umgang mit Fehlern.

## Schnellstart

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

In der Sitzung sieht das Modell jetzt `echo` unter dem Server `local`. Mit `/mcp list` (oder `/mcp full` für die Parameterschemata) bestätigst du die
Entdeckung:

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

Die Argumente des Tools `echo` sind:

```json
{"message":"hello","uppercase":true}
```

Das erfolgreiche Ergebnis ist `HELLO`. So prüfst du das Skript direkt ohne Modell:

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## Dateivertrag

| Aspekt | Regel |
|---|---|
| **Pfad** | `<workdir>/.agents/tools/<tool-name>` (ohne Endung) |
| **Tool-Name** | Der Dateiname. Muss `[A-Za-z0-9_-]+` entsprechen. Octomind überspringt Dateien, deren Name mit `-` beginnt oder andere Zeichen enthält, etwa den `.` einer Endung. |
| **Ausführbar** | Unter Unix nötig (`chmod +x`); nicht ausführbare Dateien werden übersprungen (Debug-Log). Auf Nicht-Unix-Plattformen (z. B. Windows) entfällt die Prüfung des Bits — jede vorhandene Datei gilt als ausführbar, das OS entscheidet. |
| **Shebang** | Zeile 1 darf ein `#!...` sein. Beim Header-Parsen übersprungen. Nutze für Unix-Textskripte ein Interpreter-Shebang; der direkte Start unter Windows liefert keinen Bash-/Shebang-Adapter. |
| **Header** | Führender Kommentarblock. Erkannte Präfixe: `#`, `//`, `--`. Das Parsen endet bei Code, bei der ersten Leerzeile nach Kommentarbeginn oder nach 80 Zeilen. |

Nutze eine Sprache mit unterstütztem Kommentarpräfix und installiertem Interpreter. Die Beispiele unten nutzen Bash, Python und Node; die direkte
Skriptausführung hängt von deiner Plattform ab.

## Header-Schema

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### Tags

| Tag | Erforderlich | Hinweise |
|---|---|---|
| `@description` (oder `@desc`) | ja | Freitext. Folgezeilen (ohne führendes `@`) hängen an. |
| `@param NAME TYPE DESC` (oder `@arg`) | wiederholbar | Deklariert einen Parameter. Siehe unten. Folgezeilen hängen an seine Beschreibung an. |

Unbekannte Tags werden mit Debug-Log ignoriert, damit das Format wachsen kann, ohne vorhandene Tools zu brechen.

### Parametersyntax

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **Erforderlich** — Name mit `*` voranstellen (z. B. `*target`). So zeigt octomind Pflichtparameter in `/mcp full`. Das `*` muss direkt am Namen hängen: `*target`, nicht `* target`.
- **Optional** — kein Präfix. Das ist der Standard.
- **TYPE** — einer aus `string`, `number`, `integer`, `boolean`, `array`, `object`. Gängige Aliase (`str`→string, `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object) werden normalisiert. Fehlt der Typ oder ist er unbekannt, gilt `string`.
- **DESCRIPTION** — alles nach dem Typ, mit einzelnen Leerzeichen zusammengefügt. In den Parameterdocs des Tools gezeigt.

Ein `*` ohne Namen (z. B. `@param * string ...`) oder eine leere Zeile `@param` wird still übersprungen (Debug-Log). Verschwindet ein Parameter, prüfe die Form des Namens.

Beispiel mit allen Varianten:

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### Schemaerzeugung

Der Header wird in eine gewöhnliche JSON-Schema-Tooldefinition umgewandelt:

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

Das Schema sagt dem Modell, welche Werte es senden soll. Der lokale Ausführer prüft vor dem Start weder Pflichtfelder noch Typen: validiere die
Eingaben im Skript selbst. Optionale Parameter haben keine erzeugten Standardwerte; Arrays haben kein Elementschema, Objekte in diesem Header-Format
kein verschachteltes Schema.

## Aufrufkonvention

Ruft das Modell das Tool auf, startet octomind das Skript mit:

| Kanal | Inhalt |
|---|---|
| **stdin** | JSON-Objekt aller Parameter (`{"message":"hi","uppercase":true}`). Ein Schreiben, dann EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | Jeder Parameter als eigene Variable. Strings, Zahlen und Booleans in natürlicher Textform; Arrays und Objekte als JSON-String; `null` wird zum Leerstring. Nur gelieferte Schlüssel werden gesetzt. |
| **env `OCTOMIND_TOOL_NAME`** | Der Tool-Name, falls ein Binary mehrere bedient. |
| **env `OCTOMIND_WORKDIR`** | Das Arbeitsverzeichnis der Sitzung (auch `cwd`). |
| **stdout** | Ergebnisinhalt, den das Modell sieht. |
| **stderr** | Nicht-leeres stderr wird unter der Markierung `[stderr]` ans Ergebnis gehängt — auch bei Erfolg (Exit 0). Nutze stderr nur für Inhalt, den das Modell sehen soll; Fortschrittsmeldungen gehören nicht dorthin. |
| **Exit-Code** | Ungleich null → Tool-Fehler. Die Meldung ist `local tool '<name>' exited with status <status>`, gefolgt (wenn nicht leer) von einem `[stderr]`-Block und dann einem getrennten `[stdout]`-Block. |

Wähle den Eingabestil, der zur Sprache passt. Bash-Skripte lesen meist Umgebungsvariablen, Python-Skripte parsen oft stdin-JSON. Die JSON-Nutzlast und
die gelieferten Parametervariablen kommen bei jedem Aufruf. Das Kind erbt auch die Elternumgebung, exportiere `OCTOMIND_PARAM_*` also nicht global.
Positionsargumente werden nicht übergeben.

### Bash-Beispiel (über Umgebung)

Speichere dies als `.agents/tools/greet` und mache es ausführbar, wie im Schnellstart.

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Python-Beispiel (stdin-JSON)

Speichere dies als `.agents/tools/sum-values`:

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

Zum Beispiel nach dem Speichern:

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

Das Ergebnis ist `6`.

### Node-Beispiel

Speichere dies als `.agents/tools/capitalize` und mache es ausführbar:

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## Entdeckung und Lebenszyklus

- **Wann**: immer, wenn Octomind die Funktionsliste neu baut, und erneut beim Routen bzw. Ausführen eines lokalen Tools. Die Entdeckung ist ein `read_dir` plus Header-Parsen; es gibt keinen Cache.
- **Wo**: im **aktuellen Arbeitsverzeichnis der Sitzung**: dort, wo du Octomind gestartet hast, oder im Verzeichnis, das dein ACP- oder WebSocket-Client gesetzt hat.
- **Immer an**: automatisch an die Tool-Liste jeder Rolle angehängt. Du brauchst keinen `[[mcp.servers]]`-Eintrag, und es gibt keinen `allowed_tools`-Filter. Ausnahmen: Nur-Lese-Sitzungen, mit `tap create` angelegte Rollen und Rollen ohne MCP-Server bekommen keine lokalen Tools.
- **Namenskonflikte**: heißt ein lokales Tool wie ein Tool eines Servers der Rolle, scheitert der Sitzungsstart mit `Duplicate tool names` und nennt beide Quellen; benenne das Skript um. Passt der Name zu einem während der Sitzung hinzugefügten Tool, hat dieses Vorrang. Du kannst `shell` nicht versehentlich kapern, indem du ein Skript `shell` nennst.
- **Neuladen im Betrieb**: ändern und speichern — die Ausführung liest das Skript neu; der nächste Aufbau der Funktionsliste kündigt das neue Schema an. Kein Neustart nötig.

## Fehler und Sonderfälle

| Symptom | Ursache | Lösung |
|---|---|---|
| Tool erscheint in `/mcp` nicht unter Server `local` | Nicht ausführbar (Unix) | `chmod +x .agents/tools/<name>` |
| Tool erscheint in `/mcp` nicht unter Server `local` | Header ohne `@description` | Zeile ergänzen; das Debug-Log zeigt `parse … failed: missing @description` |
| Tool erscheint in `/mcp` nicht unter Server `local` | Dateiname mit `.` (z. B. `mytool.sh`) oder mit `-`/`.` am Anfang | Endung und führende Satzzeichen entfernen — `mytool` |
| Ausgabe hat Ersatzzeichen | Binäres bzw. Nicht-UTF-8-stdout wird verlustbehaftet dekodiert | UTF-8-Text liefern; JSON ist optional |
| Tool läuft in den Timeout | Grenze von 300 Sekunden für das Senden der Eingabe und das Warten auf die Ausgabe; für lokale Tools nicht konfigurierbar | Skript schneller machen oder in mehrere Aufrufe teilen |
| Parameterwerte wirken falsch | Skript setzte Vorhandensein bzw. Typ voraus, ohne zu prüfen | Pflichtfelder im Schema markieren und Eingaben im Skript prüfen |

Der 300-Sekunden-Timer umfasst das Schreiben auf stdin und das Warten auf Ausgabe, nicht Startwiederholungen. Wenn ein Aufruf endet,
in den Timeout läuft oder abgebrochen wird, beendet Octomind das Skript und die Prozesse, die es gestartet hat. Halte
Skripte begrenzt und lies stdin, wenn du große JSON-Nutzlasten annimmst.

Warum Dateien bei der Entdeckung übersprungen wurden, siehst du mit höherer Protokollstufe: Konfiguration `log_level = "debug"`, Sitzungsbefehl
`/loglevel debug` oder Tracing. `--log-level` gehört zu `octomind config` und speichert die Einstellung.

```text
/loglevel debug
/mcp full
/loglevel info
```

Um Debug-Logging für spätere Starts zu speichern:

```bash
octomind config --log-level debug
```

## Sicherheitshinweise

Lokale Tools sind **beliebiger Code auf der Disk**, und sie laufen mit denselben Rechten wie octomind. Gedacht sind sie für
Skripte, die die Projektautoren geschrieben und ins Repo committet haben. Behandle `.agents/tools/` wie `scripts:` in `package.json` oder ein `Makefile`: vertraue der
Quelle.

Checkst du ein fremdes Projekt mit lokalen Tools aus, prüfe sie, bevor das Modell sie aufrufen darf. Die Entdeckung kündigt nur Schemata an; ein
gewähltes Tool-Skript läuft dann mit den Prozessrechten von Octomind.

## Vergleich

| Bedarf | Nutze |
|---|---|
| Fach-*Anweisungen* in den Kontext bringen | [Skills](15-skills.de.md) |
| Einmalige projektbezogene *Aktion* (veröffentlichen, linten, interne Daten holen) | **Lokale Tools** |
| Wiederverwendbares projektübergreifendes Tool mit Schema, Prompts, mehrstufiger Logik | Einen Tap mit MCP-Server schreiben |
| Tool mit langlebigem Prozess | Externer `stdio`-/`http`-MCP-Server in `[[mcp.servers]]` |

## Quellenverweise

| Bereich | Quelle |
|---------|--------|
| Header, Schema, Entdeckung, Ausführung | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| Registrierung und Routing | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| Befehle zum Ansehen und Protokollieren | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## Siehe auch

- [Skills](15-skills.de.md)
- [MCP-Tools](07-mcp-tools.de.md)
- [Guardrails](18-guardrails.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
