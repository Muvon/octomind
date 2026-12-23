# Schnellstart: die Octomind-CLI kennenlernen

Installiere Octomind, wähle, woher die Modelle kommen, und starte eine interaktive Sitzung. Lerne dann die Befehle für den Alltag.

## In zwei Befehlen starten

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

Der erste Befehl installiert das Binary. Der zweite entspricht `octomind run`. Beim ersten interaktiven Start, bevor es eine Konfiguration gibt,
fragt er, woher die Modelle kommen:

| Auswahl | Was passiert |
|--------|--------------|
| Octomind hub (recommended) | Führt die Browser-Anmeldung von `octomind login` aus und behält `octohub:auto` für alle drei Modelle. |
| Ein Anbieter aus der Liste | Fragt fehlende Schlüssel mit verdeckter Eingabe ab, speichert sie im Nutzer-`.env` und lässt dich Modelle wählen. |
| `local` | Nutzt einen Modellserver auf diesem Rechner, unter `localhost:11434`, sofern `LOCAL_API_URL` nicht gesetzt ist. Fragt keinen Schlüssel ab und listet dessen Modelle. |
| Skip for now | Schreibt die Standardkonfiguration unverändert (`octohub:auto`). |

Anbieter, deren Schlüssel schon in deiner Umgebung liegt, stehen zuerst. Nach der Wahl des Hauptmodells fragt die Einrichtung, ob die
Komprimierung es auch nutzen soll; antworte `n`, um ein günstigeres zu wählen. Esc auf dem ersten Bildschirm wirkt wie Skip.

Der Start löst dann den Standard-Tap-Agenten `assistant` auf. Mit `octomind configure` wechselst du später Anbieter oder Modelle. Nicht-interaktive
Läufe (gepipte Eingabe, `--format`, `--daemon`) legen die Standardkonfiguration ohne Nachfrage an.

Der erste Einsatz eines Tap-Agenten holt Manifest und Abhängigkeiten, braucht also Netzwerkzugang. Sobald der Prompt erscheint, bitte Octomind, das
Projekt in deinem Startverzeichnis zu untersuchen, zu erklären, zu ändern oder zu prüfen.

## Eigenen Schlüssel mitbringen

Der Hub ist optional. Führe `octomind configure` aus, wähle deinen Anbieter, gib den Schlüssel ein und wähle die Modelle. Unter
[KI-Anbieter](04-providers.de.md#eigene-schlüssel-mitbringen) setzt du Schlüssel und Modelle von Hand.

## Eine erste Aufgabe probieren

Gib am Prompt der Sitzung eine Anfrage ein:

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind kann die für die aktive Rolle aktivierten Tools nutzen. Sieh dir die Tools an, bevor du Dateiänderungen, Shell-Befehle oder Delegation
verlangst; das geholte Manifest eines Taps bestimmt, welche Fähigkeiten verfügbar sind:

```text
/mcp
```

## Wichtige Sitzungsbefehle

| Befehl | Zweck |
|---------|---------|
| `/help` | Die Befehle der aktiven Rolle zeigen |
| `/info` | Sitzungs-, Token- und Kostendetails zeigen |
| `/status [agents\|monitors\|jobs]` | Hintergrundaktivität zeigen |
| `/model <provider:model>` | Das Modell der Sitzung wechseln |
| `/image <path>` | Ein Bild an die nächste Nachricht hängen |
| `/done` | Kontextkomprimierung erzwingen (mit dem Plugin Besydr auch die Extraktion von Lehren starten) |
| `/clear` | Terminal leeren |
| `/copy [scope]` | Letzte Antwort kopieren oder `assistant`/`user`/`all` |
| `/reply [N]` | Eine frühere Antwort in den Prompt zitieren, um sie Punkt für Punkt zu beantworten; `>` am Zeilenanfang wählt einzelne Zeilen |
| `/exit` | Die Sitzung beenden; `Ctrl+D` beendet auch die interaktive Eingabe |

Sieh dir zum Beispiel eine Sitzung an, beende eine Aufgabe und verlasse sie:

```text
/help
/info
/status
/done
/exit
```

Beispiele zum Modellwechsel und zum Anhängen von Bildern stehen unter [Sitzungen](05-sessions.de.md).

## Rolle oder Tap-Agenten wählen

Das optionale Positionsargument von `octomind run` ist ein Tag:

- Ein Name wie `developer` startet den gleichnamigen Tap-Agenten aus den konfigurierten Taps, außer ein lokaler `[[roles]]`-Eintrag trägt denselben Namen; die lokale Rolle hat Vorrang.
- Ein Tag `<namespace>:<variant>` startet eine Variante eines privaten Taps, etwa `acme:reviewer`. Taps gruppieren Agenten in Namensräume: `developer` ist der Basis-Agent des Namensraums `developer`, und `acme:default` ist der Basis-Agent `acme`. Eine nicht vorhandene Variante ergibt einen Fehler, der die Varianten des Namensraums listet. Ein Spezialgebiet ist ein Skill, und eine Variante ist die Ausnahme: [Skill oder Variante](../integration/04-tap-system.de.md#skill-oder-variante).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

Ein Name wählt eine konfigurierte lokale Rolle, sonst einen Tap-Agenten. Ein vollständiges Beispiel einer lokalen Rolle steht unter [Rollen](06-roles.de.md),
die Auflösung aus der Registry im [Tap-System](../integration/04-tap-system.de.md).

## Sitzungen benennen und fortsetzen

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## Nicht-interaktiv ausführen

`--format` schaltet `octomind run` auf stdin-gesteuerten Betrieb. `plain` liefert Text, `jsonl` Ereignisse. Das Positionsargument ist das Agent-Tag,
pipe den Prompt also über stdin:

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Gepiptes stdin wählt auch ohne `--format` den nicht-interaktiven Betrieb mit reiner Ausgabe. Leeres stdin ist ein Fehler.

## Häufige Fragen

**Warum braucht der Start Netzwerkzugang?** Die Tap-Auflösung holt Agentendefinitionen und führt gegebenenfalls Abhängigkeitsinstallationen aus;
Modellanfragen brauchen ebenfalls Zugang zum gewählten Anbieter. Für eine gescheiterte Anmeldung auf einem Rechner ohne Bildschirm:

```bash
octomind login --no-browser
```

**Warum sagt ein Befehl, es sei keine Eingabe geliefert worden?** Ein nicht-interaktiver Lauf braucht einen nicht leeren Prompt auf stdin:

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## Siehe auch

- [Konfiguration](03-configuration.de.md) — Modelle, Rollen, Tools und Grenzen anpassen
- [KI-Anbieter](04-providers.de.md) — OctoHub wählen oder Anbieter-Zugänge konfigurieren
- [Sitzungen](05-sessions.de.md) — interaktive und dauerhafte Sitzungen verwalten
- [MCP-Tools](07-mcp-tools.de.md) — die verfügbaren Tools verstehen
