# Rollen und Tool-Berechtigungen für KI-Agenten

Konfiguriere Rollen, um System-Prompts, Modelleinstellungen und Tool-Freigaben eines KI-Agenten zu wählen, und prüfe die wirksamen
Berechtigungen. Diese Anleitung ist für Nutzer, die lokale Rollen anlegen oder die Berechtigungen eines Tap-Agenten prüfen.

## So funktionieren Rollen

Jede Sitzung läuft mit einer Rolle. Die Rolle bestimmt:

- **System-Prompt** — Anweisungen für die KI
- **Zugriff auf MCP-Server** — welche Tool-Server verfügbar sind
- **Tool-Berechtigungen** — welche konkreten Tools nutzbar sind
- **Modellprofil** — optionale `[roles.model]`-Überschreibungen, die von `[model]` erben

> **Rolle gegen Tap-Agent.** Eine **Rolle** ist ein schlichter `[[roles]]`-Eintrag deiner Konfiguration, angesprochen über seinen Namen (z. B. `helper`). Ein **Tap-Agent** ist ein fertiges, in einem Tap (Registry von Agenten) veröffentlichtes Manifest, angesprochen über seinen Namen (z. B. `developer`). Ein Name ohne passende Rolle in deiner Konfiguration wird über die Registry aufgelöst: das Manifest wird geholt und über deine Konfiguration gelegt. Eine gleichnamige Rolle deiner Konfiguration hat Vorrang. Ein Tag eines Tap-Agenten ist `<namespace>` (Basis-Agent eines Namensraums, etwa `developer`) oder `<namespace>:<variant>` (Variante eines privaten Taps, etwa `acme:reviewer`; ein Spezialgebiet ist ein Skill, siehe [Skill oder Variante](../integration/04-tap-system.de.md#skill-oder-variante)). Details unter [Tap-System](../integration/04-tap-system.de.md).

## Ausgelieferte Konfigurationsrollen und Tap-Agenten

Es hilft zu wissen, was ab Werk existiert. Die Standardkonfiguration liefert drei schlichte Rollen, und der Standard-Tap (`muvon/tap`, GitHub-Repo
`github.com/muvon/octomind-tap`) bringt Tap-Agenten, die per Name angesprochen werden:

| Art | Kennung | Was es ist |
|------|------------|------------|
| Konfigurationsrolle | `task_refiner` | Verfeinerung der Anfrage ohne ausdrückliche Serververweise |
| Konfigurationsrolle | `task_researcher` | Recherchehilfe, die ausdrücklich `view` gewährt, wenn `filesystem` aufgelöst wird |
| Konfigurationsrolle | `reduce` | Zusammenfassen/Reduzieren ohne ausdrückliche Serververweise |
| Tap-Agent | `assistant` | Der `default`-Wert der Konfiguration; Prompt und Tools kommen aus dem aufgelösten Manifest |
| Tap-Agent | `developer` | Beispiel-Entwicklungsagent; Prompt und Tools kommen aus dem aufgelösten Manifest |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

Übergib den exakten Agentennamen; Platzhalter funktionieren nicht. Sieh nach dem Start nach, welche Tools die Sitzung hat:

```text
/role
/mcp list
```

## Eigene Rollen definieren

Füge diesen vollständigen Rolleneintrag in `roles.toml` neben der erzeugten `config.toml` ein. Nutze `[[roles]]` mit einem `name`, keine nach der
Rolle benannte Tabelle. Wähle einen eindeutigen schlichten Namen; zu Kollisionen siehe [Vorrang von Rollen](#vorrang-von-rollen).

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### Felder einer Rolle

`name`, `system` und `welcome` definieren die Rolle. `[roles.model]` ist optional; jedes darin weggelassene Feld erbt von `[model]`.

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `name` | string | ja | Rollenkennung |
| `system` | string | ja | System-Prompt (unterstützt [Vorlagenvariablen](../reference/04-environment-variables.de.md#vorlagenvariablen)) |
| `welcome` | string | ja | Willkommensnachricht beim Sitzungsstart |
| `model` | table | nein | Teilweises Modellprofil; weggelassene Felder erben von `[model]` |
| `mcp` | table | nein | Wenn vorhanden, `server_refs` und `allowed_tools` angeben; fehlt sie, sind beide leer |

`[roles.model]` akzeptiert jedes Feld der Haupttabelle `[model]`.

**Rangfolge der Modellauflösung.** Setzen mehrere Quellen ein Modell, nutzt Octomind das erste in dieser Reihenfolge:

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

Das `[roles.model]` einer Rolle darf jede Teilmenge des vollständigen Profils überschreiben. Fehlende Felder werden durch die Kette geerbt; ohne
den Block gilt das geerbte Profil unverändert. Alles zur Modellwahl steht unter [Anbieter](04-providers.de.md).

Zur mehrstufigen Ausführung außerhalb einer Sitzung siehe [Workflows](09-workflows.de.md).

## Tool-Berechtigungen

### Serververweise

`server_refs` listet ausdrückliche Server-Freigaben. Ersetze zum Beispiel die MCP-Tabelle der Rolle `helper` durch:

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

Ein leeres `server_refs` entfernt ausdrückliche Freigaben, doch Server mit exaktem `auto_bind` treten weiter bei. Interaktive CLI-Sitzungen bekommen
außerdem `schedule` und `monitor` aus `orchestration`, auch ohne Serververweise. Diese Ergänzung gewährt selbst kein `tap`.

Ein `server_refs`-Eintrag mit einem Server, der nicht in der globalen Registry steht, wird **still verworfen** (nur ein Debug-Log:
`referenced by role but not found in global registry`). Siehe den Hinweis zu `filesystem` unten.

### Erlaubte Tools

`allowed_tools` steuert Tools innerhalb ausdrücklich verwiesener Server. Diese alternative Tabelle nutzt nur Server der Standardvorlage:

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

Die vier eingebauten Server und ihre Tool-Gruppen stehen unter [Konfiguration](03-configuration.de.md#mcp-server).

`filesystem` ist nicht in der Standard-Registry deklariert. Liefere es über deine externe MCP-Konfiguration oder eine Tap-Fähigkeit, bevor du die
Beispiele unten nutzt. Die Tool-Namen gehören zum Schema dieses externen Servers; sieh sie dir an, bevor du filterst:

```text
/mcp list
/mcp full
```

**Mustersyntax:**

- `"server:*"` — alle Tools eines Servers
- `"server:prefix_*"` — Präfix-Treffer innerhalb eines Servers (z. B. passt `filesystem:sh*` auf `shell`)
- `"server:tool_name"` — ein bestimmtes Tool
- `"tool_name"` (ohne Doppelpunkt) — abwärtskompatible Form: passt auf diesen Tool-Namen in **allen** verwiesenen Servern
- Leeres Array `[]` — kein Filter der Rolle; der `tools`-Filter jedes registrierten Servers gilt weiter

Eine nicht leere Erlaubnisliste ohne passendes Muster entfernt einen ausdrücklich verwiesenen Server. Ein Rollenfilter ersetzt den `tools`-Filter
des Servers, `server:*` zeigt also alle seine Tools, auch wenn der Registry-Eintrag enger filterte.

### Wirksame Berechtigungen

Eine Rolle greift nicht auf eine globale Erlaubnisliste zurück. Gibst du `[roles.mcp]` an, setze beide Felder:

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

Tool-Freigaben sind keine OS-Sandbox. Das interaktive `monitor` kann Befehle ausführen; Laufzeit-Tools und automatische Aktivierung von Fähigkeiten
können Tools hinzufügen. Ausführbare Projektdateien unter `.agents/tools/` kommen ebenfalls unabhängig von Rollen-Erlaubnislisten hinzu, wenn die
Sitzung MCP-Server hat. Sieh nach Aktivierung oder Rollenwechsel in `/mcp list`.

Um die automatische Aktivierung von Fähigkeiten abzuschalten, ändere diesen Wurzelschlüssel vor allen Tabellenköpfen:

```toml
auto_capabilities = false
```

Das entfernt weder interaktive Sitzungs-Tools noch projektlokale Tools. Die Laufzeit-Tools stehen unter [MCP-Tools](07-mcp-tools.de.md).

## Server automatisch binden

MCP-Server können sich automatisch an bestimmte Rollen hängen. Speichere zum Beispiel dies als `mcp-core.toml` im Konfigurationsverzeichnis, um die
vorhandene Serverdefinition `core` zu ersetzen und an den exakten Agentennamen zu binden:

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` passt den Rollennamen **exakt**.

Der gebundene Server kommt automatisch in die `server_refs` der Rolle, auch wenn er nicht gelistet ist. Es gibt eine zweite, leicht übersehene Hälfte:

- Nutzt die Rolle bei neu hinzugefügten Serververweisen ein **beschränktes** `allowed_tools` (nicht leere Liste), hängt auto-bind auch `"<server>:*"` an `allowed_tools` an, damit nachgelagerte Verbraucher mit dem hinzugefügten Server übereinstimmen.
- Ist `allowed_tools` **leer** (unbeschränkt), ist kein Patch nötig — alles vom gebundenen Server ist schon erlaubt.

Hatte der Rollenfilter einen ausdrücklichen Verweis ausgeschlossen, kann auto-bind den Server wieder hinzufügen. Der `tools`-Filter des Servers gilt
für die automatisch gebundene Definition weiter. Prüfe das Ergebnis:

```bash
octomind run developer
```

```text
/mcp list
```

## Beispielrollen

Füge diese Einträge in `roles.toml` ein. Sie setzen voraus, dass du einen Server `filesystem` mit `view` und `text_edit` registriert hast; nutze die
[Einrichtung externer Server](03-configuration.de.md#mcp-server) mit diesem Servernamen und deinem installierten Programm. Sie zeigen Server-Freigaben,
keine vollständige Sandbox.

### Voller Entwicklerzugriff

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### Analyst mit Lese-Freigabe

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### Dokumentationsschreiber

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## Eigene Rollen nutzen

Nach dem Einfügen der Beispiele und dem Konfigurieren des Dateisystem-Servers startest du jede mit ihrem lokalen Namen:

```bash
octomind run developer
octomind run analyst
octomind run docs
```

Das Beispiel `docs` braucht Zugangsdaten für OpenAI. In der ausgelieferten Konfiguration gibt es keine schlichte Rolle `developer`; das Beispiel oben
legt sie an, und eine lokale Rolle hat Vorrang vor dem gleichnamigen Tap-Agenten. Ohne sie startet `octomind run developer` den Tap-Agenten
`developer`.

### Rollen mitten in der Sitzung wechseln

Diese Namen ohne Präfix meinen ausdrücklich lokale `[[roles]]`-Einträge aus den Beispielen oben:

```text
/role
/role analyst
```

Ein erfolgreicher `/role`-Wechsel baut den System-Prompt neu auf, initialisiert MCP neu, wendet das aufgelöste Modellprofil der neuen Rolle an und
speichert die Rolle in die Sitzung. Die globale Konfiguration bleibt unverändert. Das Anwenden des Profils kann eine frühere Wahl per `/model` oder
`/effort` ersetzen; wende die Befehle nach dem Wechsel bei Bedarf erneut an.

### Vorrang von Rollen

Zwei verschiedene Fälle — verwechsle sie nicht:

1. **Namenskollision zwischen Manifest und Konfiguration.** Enthält ein Tap-Manifest einen `[[roles]]`-Eintrag, dessen `name` eine in deiner Basiskonfiguration definierte Rolle doppelt, **hat die Basisrolle Vorrang**, und die gleichnamige Rolle des Manifests wird übersprungen (die Zusammenführung entdoppelt nach Name, die Basis hat Vorrang).
2. **Eine lokale Rolle mit dem Namen eines Tap-Agenten hat Vorrang.** `octomind run developer` startet dann deine lokale Rolle `developer`, nicht den Tap-Agenten. Nutze einen Namen, den kein Tap-Agent hat, wenn du beides willst.

> **Unbekannte schlichte Rollennamen werden abgelehnt.** Vom Nutzer gegebene Namen ohne Präfix werden vor Sitzungsaufbau oder `/role`-Wechsel geprüft, außer der Name ist ein Tap-Agent wie `developer` (eine gleichnamige lokale Rolle hat Vorrang). Ein Tag mit `:`, das kein Tap hat, scheitert mit einem Fehler, der die Varianten seines Namensraums listet oder sagt, dass kein installierter Tap es hat. Schreibe lokale Rollennamen exakt.

## Fehlerbehebung

**Warum fehlt ein Tool?** Prüfe, dass sein Server registriert, verwiesen oder automatisch gebunden ist und von der Erlaubnisliste getroffen wird.
Sieh dann Verbindungsstatus und Schemata an:

```text
/mcp health
/mcp full
```

**Warum gibt es Tools bei leerem `server_refs`?** Prüfe auto-bind, die interaktive Ergänzung `schedule`/`monitor`, automatische Fähigkeiten und
projektlokale Tools. Leere ausdrückliche Freigaben beschreiben nicht die ganze Laufzeit.

**Warum entfernt eine Rollenänderung alte Einstellungen?** Definieren mehrere Konfigurationsdateien eine Rolle mit demselben Namen,
ersetzt der letzte Eintrag die früheren vollständig. Wiederhole seine Pflichtfelder. Tap-Manifeste funktionieren umgekehrt: eine Rolle oder ein
MCP-Server, den deine Konfiguration schon unter demselben Namen hat, bleibt erhalten. Prüfe nach der Änderung:

```bash
octomind config --validate
```

## Siehe auch

- [Konfiguration](03-configuration.de.md)
- [KI-Anbieter](04-providers.de.md)
- [Sitzungen](05-sessions.de.md)
- [MCP-Tools](07-mcp-tools.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
