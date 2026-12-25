# Automatisierte KI-Code-Reviews in CI/CD-Pipelines

Füge einer CI-Pipeline Reviews durch Octomind hinzu, mit Prompts über stdin, strukturierten Ergebnissen und einer Shell-Schranke für
Pull-Requests.

## Loslegen

Installiere Octomind nach der [Installationsanleitung](../usage/01-installation.de.md) und stelle `git` und `jq` in deinem CI-Runner bereit. Melde dich
lokal an und speichere dann den erzeugten `OCTOHUB_API_KEY` im Secret-Manager deiner CI:

```bash
octomind login
```

Die Ausgabe der Anmeldung zeigt die Datei mit dem Schlüssel. Das ausgelieferte Hauptmodell ist `octohub:auto`; spiele das Geheimnis als
`OCTOHUB_API_KEY` in die Runner-Umgebung ein. `run` nimmt als Positionsargument nur eine Rolle oder ein Tap-Tag; der Prompt kommt über stdin.

## Das Ausgabeformat wählen

Diese zwei Dinge solltest du wissen, bevor du das Skript schreibst:

1. **`--format plain` ist zum Lesen für Menschen, nicht für Skripte.** Die Antwort des Assistant steht zwischen horizontalen Linien `─────` und wird standardmäßig als Markdown dargestellt; Terminal-Stile kommen dazu, wenn die Umgebung sie unterstützt. Das ist keine Eingabe für `jq`.
2. **`--format jsonl` ist die Ausgabe, die dein Skript parsen kann.** Es gibt einen *Strom* typisierter JSON-Objekte aus, eines je Zeile — `assistant`, `cost` und (wenn vorhanden) `thinking`, `tool_use`, `tool_result`, `status`. Es ist KEIN einzelnes JSON-Objekt. Für die Antwort filterst du die `assistant`-Zeile(n) aus dem Strom.

> **Strukturierte Ausgabe:** `octomind run --schema <PATH>` lädt ein JSON-Schema und verlangt, dass das aufgelöste Modell schemagebundene Ausgabe unterstützt. `--format jsonl` steuert weiter den Transport: die Modellantwort erscheint in `assistant`-Ereignissen im JSONL-Strom. Strikte Schema-Durchsetzung wird beim Anbieter angefordert.

> **Zu Agenten:** die Befehle unten nutzen den Tap-Agenten `developer`. Er kommt über den eingebauten Standard-Tap `muvon/tap`, der beim ersten Gebrauch geklont und danach im Hintergrund aufgefrischt wird. Siehe [Tap-System](../integration/04-tap-system.de.md).

### Einfach: Review aus stdin

Checke den Head des Pull-Requests aus und hole den Zielbranch. Die Beispiele nutzen `origin/main`; ersetze deine Ziel-Ref, falls sie abweicht. In
einem flachen Checkout hole genug Verlauf, damit Git den gemeinsamen Vorfahren findet. Die drei Punkte in `git diff origin/main...HEAD` vergleichen
diesen Vorfahren mit `HEAD`, Änderungen nur auf dem Zielbranch bleiben also aus dem Review.

Im nicht interaktiven Modus liest Octomind die **gesamte** Nachricht aus stdin — ein einziger Strom. Kombiniere keine Pipe mit einem Here-String
(`<<<`); nur eines davon erreicht stdin, das andere fällt still weg. Baue den ganzen Prompt samt Diff und leite ihn einmal durch:

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

Die Ausgabe von `--format plain` ist gerahmt und eventuell gestylt, für einen lesenden Menschen in Ordnung. Nutze JSONL, um die Antwort
programmatisch zu holen.

## Ein strukturiertes Review konfigurieren

Lege eine Schemadatei an, übergib sie mit `--schema`, laufe mit `--format jsonl` und ziehe dann die letzte `assistant`-Nutzlast aus dem Strom:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

Speichere das als `review-schema.json` in der Repository-Wurzel. Speichere das folgende Skript als `ci-review.sh`:

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## Die CI-Schranke ausführen

Führe das Skript aus der Repository-Wurzel aus. Konfiguriere deinen CI-Job so, dass er bei einem Exit-Status ungleich null scheitert.

```bash
bash ci-review.sh
```

Das Skript endet mit 1 bei einer verlangten Änderung oder einem Befund der Schwere `error`. `set -euo pipefail` lässt den Job auch bei Befehls-,
Anbieter- und JSON-Parse-Fehlern scheitern. Ein rein menschenlesbares Review mit `--format plain` blockiert nichts, auch wenn es Befunde enthält.

Für ein mehrstufiges Review siehe [eigene Entwicklungsworkflows](03-custom-development-workflow.de.md).

## Saubere CI-Logs

Damit die CI-Ausgabe übersichtlich bleibt:

- Der nicht interaktive Modus (`--format plain`/`jsonl` mit gepiptem stdin) zeigt keinen Spinner und keine Animationen — die erscheinen nur im interaktiven Terminal.
- Setze `log_level = "none"` in der Konfiguration (oder `octomind config --log-level none`), um Infomeldungen zu unterdrücken.
- Beschränke Schreibzugriffe mit `--sandbox` (oder `sandbox = true`). Die OS-Richtlinie erlaubt den Arbeitsbaum und die in der Sandbox-Implementierung beschriebenen plattformspezifischen Zustands- und Temp-Pfade. Octomind kann die konfigurierten Datei- und Shell-Tools nutzen, nicht nur den Diff, den du hineinleitest.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

Die Sandbox beschränkt Schreiben auf unterstützten Linux-/macOS-Systemen; sie erlaubt neben dem Checkout auch Zustandspfade. Sie macht den Checkout
nicht schreibgeschützt. Nicht unterstützte Plattformen warnen und laufen ohne Schreibschutz weiter; auch Linux kann ohne Durchsetzung weiterlaufen,
wenn Landlock fehlt.

## Häufige Fragen

- **Warum wirkt stdin leer?** Leite einen nicht leeren Prompt durch. Ein Diff kann leer sein, nimm also die Anweisung auch dann mit, wenn keine Datei geändert wurde. `--format` mit Terminal-stdin scheitert, außer im Daemon-Modus.
- **Warum scheitert `jq`?** Parse JSONL als Strom, wähle die letzte `assistant`-Antwort und parse dann deren `content`. Verkette keine getrennten Antworten und gib `jq` keine gerahmte Plain-Ausgabe.
- **Warum scheitert die Schema-Anfrage?** Das aufgelöste Modell muss strukturierte Ausgabe unterstützen, und der Anbieter muss dein Schema annehmen. `--schema` liest ein JSON-Objekt aus einer Datei; es macht aus dem Plain-Transport kein JSONL.

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Eigene Entwicklungsworkflows](03-custom-development-workflow.de.md)
