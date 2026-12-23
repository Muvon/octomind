# Eigene Befehle, Agenten und Prompt-Vorlagen

Füge Octomind eigene Befehle, ACP-Subagenten und Prompt-Vorlagen hinzu: definiere sie in einer TOML-Datei im Konfigurationsverzeichnis.

## Loslegen

Der ausgelieferte Befehl `reduce` komprimiert den Gesprächsverlauf über die lokale Rolle `reduce`. In einer bestehenden Sitzung:

```text
/run
/run reduce
```

Unter Unix kannst du die [Konfiguration neu laden](03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix), um Befehle zu laden, die auf vorhandene
Rollen zielen. Fügt die Änderung einen `[[roles]]`-Eintrag hinzu, etwa `analysis` unten, wird das ganze Neuladen abgelehnt; starte Octomind
stattdessen neu. Ein frischer Start sieht so aus:

```bash
octomind run assistant
```

Konfigurationsorte und Laderegeln stehen in der [Konfigurationsreferenz](../reference/03-config-reference.de.md).

## Erweiterungsarten

- **Befehle** — über ACP laufende Schritte, interaktiv mit `/run <name>` ausgelöst (`[[commands]]`).
- **Agenten** — installierte oder sitzungsprivate Tap-Rollen, an die über `orchestration:tap` delegiert wird.
- **Prompts** — wiederverwendbare Vorlagen, mit `/prompt <name>` eingereiht (`[[prompts]]`).

All das definiert der Nutzer (oder ein Tap liefert es). Die Standardkonfiguration bringt einen Befehl (`reduce`) und einen Agenten
(`context_gatherer`) mit.

## Eigene Befehle

Befehle laufen mit `/run <name> [input]` und werden über ACP (Agent Client Protocol) ausgeführt. Modell, System-Prompt und MCP-Tool-Zugriff stehen in
`[[roles]]` — Befehle verweisen über das Feld `command` auf Rollen.

Ein als `octomind acp <role>` geschriebener Befehl läuft im Prozess der Sitzung, es wird also nichts gestartet. Jedes andere Programm wird als
Kindprozess gestartet und muss ACP über stdio sprechen. Die Fälle, in denen `octomind acp` trotzdem einen eigenen Prozess bekommt, stehen unter
[Delegation an Agenten](../integration/02-acp-protocol.de.md#delegation-an-agenten).

### Konfiguration

Das Beispiel ist ein veranschaulichender eigener Befehl — er wird nicht ausgeliefert und braucht eine passende Rolle `analysis` in `[[roles]]` (siehe
das Rollenbeispiel unten):

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`, `output_mode` und `output_role` sind **alle Pflicht** — sie haben keine serde-Standards, das Weglassen ist also ein TOML-Parsefehler.
Nur `workdir` hat einen Standard (`"."`).

### Eingabemodi

Wie der Befehl die Gesprächseingabe bekommt:

| Modus | Beschreibung |
|------|-------------|
| `"last"` | Ausdrückliche Eingabe plus die letzte Assistant-Antwort; bei leerer Eingabe die letzte Antwort oder die letzte echte Nutzeraufgabe |
| `"all"` | Chronologisches Transkript ohne Systemnachrichten, gefolgt von der aktuellen Aufgabe |
| `"summary"` | Aneinandergehängter Assistant-Text, auf 2000 Zeichen gekürzt, plus aktuelle Eingabe und die Aufforderung zur Zusammenfassung |

### Ausgabemodi

Wie die Ausgabe auf die Sitzung wirkt:

| Modus | Beschreibung |
|------|-------------|
| `"none"` | Zwischenverarbeitung, ändert die Sitzung nicht |
| `"append"` | Fügt die Ausgabe als neue Nachricht an |
| `"replace"` | Behält die erste Systemnachricht, baut Willkommen/Anweisungen neu und fügt alle Befehlsausgaben ein |
| `"last"` | Nur die letzte Antwort an die Sitzung anhängen (mehrere Ausgaben ignorieren) |
| `"restart"` | Löscht alle Nachrichten und fügt nur die letzte Befehlsausgabe ein |

### Befehlsfelder

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `name` | string | ja | Befehlsname, nach `/run` getippt |
| `description` | string | ja | Lesbarer Zweck (in der Hilfe) |
| `command` | string | ja | Auszuführender ACP-Befehl: `octomind acp <role_name>` |
| `workdir` | string | nein | Arbeitsverzeichnis (einziges Feld mit Standard: `"."`). Relative Pfade gegen das der Sitzung. |
| `input_mode` | string | ja | `"last"`, `"all"` oder `"summary"` |
| `output_mode` | string | ja | `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | ja | `"assistant"` oder `"user"` — Rolle der Ausgabenachrichten. Kein Standard; muss gesetzt werden. |

Das Feld `command` wird an Leerraum in Programm und Argumente geteilt; keine Shell wertet es aus. Bette kein Shell-Quoting, keine Pipes und keine
Umgebungszuweisungen ein. Für komplexe Startlogik zeige mit `command` auf ein Wrapper-Programm, das den ACP-Server startet. Modell, System-Prompt
und Tool-Zugriff löst die ACP-Kindrolle auf.

Beispiel einer Rollendefinition (in der Konfiguration oder aus Taps), auf die der Befehl `analysis` oben zielt:
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### Nutzung

```text
/run
/run analysis Check the assumptions in this design
```

`/run` löst Befehle über `Config::get_role_config` auf; die aktuelle Zusammenführung liefert den Rollen die globalen `[[commands]]`. Der Elternteil
nutzt die aufgelöste Befehlsmenge der aktuellen Rolle; das Programm in `command` wählt die Kindrolle. Weitere Wörter nach dem Befehlsnamen werden
seine Eingabe. Ohne sie liefert `/run` die letzte echte Nutzeraufgabe. Die Ausgabenprüfungen von Sitzung und Anfrage können die Ausführung vor dem
Start des Kindes ablehnen.

## Agenten

Wie du einen Spezialisten anlegst, ausführst und speicherst, steht unter [Arbeit an Tap-Rollen delegieren](../use-cases/05-multi-agent-delegation.de.md).

## Prompt-Vorlagen

Wiederverwendbare Prompts, mit `/prompt <name>` in die Sitzung geschickt. Der Text kommt in die Sitzungs-Inbox und wird von der Hauptschleife als
normale **Nutzernachricht** im nächsten Zug aufgenommen — die KI antwortet darauf wie auf einen frischen Nutzerzug, er wird nicht still angehängt.
Die Vorlage wird wörtlich gesendet: eine Variablenersetzung (`{role}`, `{model}` usw.) ist derzeit nicht implementiert.

Das Feld `description` ist optional; die Beispiele setzen es, du kannst es weglassen.

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### Nutzung

```text
/prompt
/prompt review
```

## Häufige Fragen

**Warum fehlt mein Befehl in `/run`?** Trage ihn in `[[commands]]` ein. Existiert seine Zielrolle schon, lade die Konfiguration unter Unix neu oder
starte Octomind neu. Hast du auch einen `[[roles]]`-Eintrag ergänzt, wird das ganze Neuladen abgelehnt; starte neu. Rufe dann `/run` erneut auf, um
die geladenen Befehle zu listen.

**Warum startet ein Befehl nicht?** Vergewissere dich, dass sein Programm installiert ist und seine Rolle auflöst. Einen Befehl zu definieren,
definiert keine Rolle.

```bash
octomind acp analysis --help
```

Das prüft die Kommandozeilensyntax; es startet und prüft die eigene Rolle nicht. Starte eine Sitzung und rufe den Befehl mit kleiner Eingabe auf:

```text
/run analysis Summarize the assumptions in the previous answer
```

**Warum hat replace mein Gespräch entfernt?** `output_mode = "replace"` behält die erste Systemnachricht, baut Willkommen/Anweisungen neu und
ersetzt das alte Gespräch durch die Befehlsausgaben. Nutze `append`, wenn du das Gespräch behalten willst.

## Quellenverweise

- [Ausgelieferte Definitionen](../../config-templates/default.toml)
- [Befehlsfelder und Eingabevorbereitung](../../src/session/layers/layer_trait.rs)
- [Ausgabemodi der Befehle](../../src/session/chat/command_executor.rs)
- [Agentenausführung](../../src/acp/driver.rs)
- [Einreihen von Prompts](../../src/session/chat/session/commands/prompt.rs)

## Siehe auch

- [MCP-Tools](07-mcp-tools.de.md)
- [Kontextkomprimierung](08-compression.de.md)
- [Workflows](09-workflows.de.md)
- [Rollen](06-roles.de.md)
- [Editor-Integration](12-editor-integration.de.md)
