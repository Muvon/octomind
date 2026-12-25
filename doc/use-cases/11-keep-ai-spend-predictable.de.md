# Ausgaben-Kontrollpunkte um jede Aufgabe legen

Setze Ausgaben-Kontrollpunkte für Anfragen und Sitzungen, damit jede Agentenaufgabe in Octomind sichtbare, vorhersagbare Kosten hat.

## Das Problem

Du startest eine kleine Aufgabe, lässt den Agenten arbeiten und merkst, dass Wiederholungen und Tool-Folgeaufrufe mehr kosten als erwartet. Ein
einzelner Kontostand sagt nicht, welche Anfrage den Anstieg verursacht hat. Du brauchst eine Schwelle je Anfrage, einen Kontrollpunkt je Sitzung und
eine Möglichkeit, die Kosten einzelner Aufgaben zu vergleichen.

## Was du einrichtest

- [Ausgabenschwellen und Konfigurationsprüfung](../reference/03-config-reference.de.md).
- [Modellprofile je Rolle](../usage/06-roles.de.md) und [Modellzuordnungen je Tap](../integration/04-tap-system.de.md).
- [`/usage`, `/info` und `/report`](../reference/02-session-commands.de.md) zur Buchhaltung für Konto und Sitzung.
- [Einstellungen zum Cache-Keepalive](../usage/08-compression.de.md), die in diesem Beispiel Leerlauf-Pings vermeiden.
- Ein [lokales Tool](../usage/17-local-tools.de.md) für einen kleinen, beobachtbaren Kontrollpunkt bei Tool-Folgeaufrufen.

## Voraussetzungen

Nutze eine Unix-Shell mit Python 3.11 oder neuer. Das Beispiel nutzt `octohub:auto` und deine bestehende Anmeldung bei Octomind. Git braucht es beim
ersten Auflösen eines Taps. Prüfe jede Voraussetzung:

```bash
octomind --version
octomind login
python3 --version
git --version
```

Eine bestehende Anmeldung meldet, dass du schon angemeldet bist. Kein externer MCP-Server nötig: du legst das einzige Projekt-Tool der Anleitung
selbst an.

## Schritte

### 1. Eine eigene Konfiguration für die Übung anlegen

Lass dieses Terminal über die Schritte offen. Die Umgebungs-Überschreibung wählt eine vollständige erzeugte Konfiguration unter dem Demoprojekt; deine
gespeicherte Anmeldung wird nicht verschoben. Konfigurationsdateien in diesem Verzeichnis werden zusammengeführt.

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. Kontrollpunkte und Modellprofile setzen

Speichere den ganzen Block als `.octomind-config/90-budget.toml`. Schlüssel oberster Ebene müssen vor jeder Tabellenüberschrift stehen. Die
USD-Werte unten sind Übungsschwellen, keine Schätzung der Kosten einer bestimmten Aufgabe.

Die Zeile `plugins` ersetzt den erzeugten `besydr`-Eintrag durch einen deaktivierten: das Plugin macht eigene Modellaufrufe, die sich in diesen
Vergleich mischen würden. Einträge werden nach `name` zusammengeführt, der letzte hat Vorrang.

Die Sitzungsschwelle fragt, ob es weitergehen soll, sobald die seit ihrem letzten Kontrollpunkt aufgelaufenen Kosten $1 erreichen. Zustimmen setzt
den Kontrollpunkt zurück. Die Anfrageschwelle stoppt die weitere Ausführung an einer geprüften Grenze, nachdem seit Beginn der aktuellen
Nutzeranfrage $0,10 angefallen sind. Ein Wert `0.0` schaltet eine Schwelle ab.

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. Einen Tap-Agenten mit eigener Modellzuordnung hinzufügen

Speichere `spend-tap/agents/spend-brief/default.toml`. Das ist ein lokaler Tap, den du schreibst, es wird also kein unveröffentlichter entfernter
Agent vorausgesetzt. Sein Manifest lässt das Modellprofil der Rolle weg: die Zuordnung `[taps]` oben wählt den Modellnamen, und er erbt die übrigen
Parameter des Hauptprofils. Die schlichte Rolle `budget` hat dagegen ein eigenes Profil mit 512 Ausgabe-Tokens.

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Registriere den Tap und validiere. Eine Laufzeit-Überschreibung `--model` hat Vorrang vor der Rollenwahl; ein Modellname der Rolle hat Vorrang
vor der Tap-Zuordnung; die Tap-Zuordnung hat Vorrang vor dem Hauptmodellnamen. Beide Beispiele nutzen hier das angemeldete Gateway.

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. Die Kontrollpunkt-Probe installieren

Dieses Skript hat keine externen Abhängigkeiten. Sein Dateiname wird zum Tool-Namen unter dem künstlichen Server `local`. Die erste Modellanfrage kann
dieses Tool verlangen; die Verarbeitung seines Ergebnisses erreicht die Ausgabenprüfungen vor einem weiteren Modellaufruf.

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. Kontoverbrauch mit einzelnen Anfragen vergleichen

Sende jede Zeile einzeln und warte die Antwort ab. `/usage` holt Ausgaben und Kontingente deines Octomind-Kontos; es ist keine Summe je Sitzung und
fasst keine Rechnungen unabhängiger Anbieterkonten zusammen. `/info` enthält Kosten und Tokens der Sitzung. `/report` liest das Sitzungslog und
gruppiert Kosten und Tool-Nutzung nach Anfrage.

Suche die beiden Anfragen im Bericht. Exakte Dollarbeträge hängen von der tatsächlichen Abrechnung des Anbieters ab; ein fester Betrag wird nicht
erwartet. Für diesen isolierten Vergleich ist der Keepalive aus und das Plugin Besydr abgeschaltet.

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. Eine niedrige Anfrageschwelle beobachten

Speichere `.octomind-config/99-probe.toml`. Der spätere Dateiname überschreibt die Anfrageschwelle aus Schritt 2. Diese winzige positive Schwelle
macht die erste kostenpflichtige Tool-Runde zum Kandidaten für einen Stopp vor dem Folgeaufruf. Den ersten Modellaufruf macht sie weder kostenlos noch
deckelt sie ihn vorab.

```toml
max_request_spending_threshold = 0.000000001
```

Starte eine frische Sitzung, damit die neue Konfiguration lädt:

```bash
octomind config --validate
octomind run budget
```

Hat der erste Aufruf positive erfasste Kosten und ruft das Tool, suche nach `REQUEST SPENDING THRESHOLD EXCEEDED` und dem Hinweis auf den
abgebrochenen Tool-Folgeaufruf. Eine reine Textantwort oder ein Eintrag mit Kosten null belegt nicht, dass der Kontrollpunkt griff. Sieh dir das
Tool-Schema an und wiederhole die ausdrückliche Tool-Anfrage.

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. Die Arbeitsschwelle wiederherstellen

Ersetze `.octomind-config/99-probe.toml` durch dieses vollständige Überschreibungsdokument oberster Ebene:

```toml
max_request_spending_threshold = 0.10
```

Führe den Tap-Agenten für eine nicht interaktive Aufgabe aus. Das optionale Argument ist ein Agentenname; die Nachricht kommt über stdin.

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## Prüfen, ob es funktioniert

Validiere die zusammengeführte Konfiguration und sieh dir die gespeicherten Einstellungen und die Startzusammenfassung an:

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

Suche eine gültige Konfiguration und `max_request_spending_threshold` gleich `0.1` in der Python-Ausgabe. `config --show` ist eine ausgewählte
Zusammenfassung, kein vollständiger TOML-Dump: nicht jedes Budget- oder Keepalive-Feld wird gedruckt. Mit eigenem Konfigurationspfad kann der
angezeigte Pfad trotzdem der Standard sein; nutze weiter den oben exportierten. Der Schwellenhinweis aus Schritt 6 ist die Verhaltensprüfung,
`/report` liefert die beobachteten Anfragekosten.

Diese Schwellen nutzen an Kontrollpunkten bereits erfasste Kosten. Laufende Anfragen können überschießen, und eine einzige Endantwort erreicht
vielleicht gar keine Prüfung bei Tool-Folgeaufrufen. Sie sind keine vorausbezahlten Reservierungen je Aufgabe. Hintergrundarbeit eines Plugins und
unabhängige externe Dienste werden auch nicht Teil einer gemeinsamen harten Obergrenze.

## Varianten

- Prüfe mit eigenem OpenAI-Schlüssel `test -n "$OPENAI_API_KEY"` und nutze `openai:gpt-5.6-sol` als Modellnamen der Rolle oder der Zuordnung `"spend-brief"`. Folge der [Anbietereinrichtung](../usage/04-providers.de.md); vergleiche gemessene Berichte.
- Entferne die `plugins`-Überschreibung, um das Plugin Besydr für Aufgaben mit Abschlussprüfung wieder laufen zu lassen, und nimm seine Modellaufrufe in den Ausgabenvergleich auf. Siehe [Besydr-Plugin](../usage/14-supervisor.de.md).
- Aktiviere `cache_keepalive_enabled = true` nur, wenn du Cache-Auffrischungen bei unterstützten Anbietern willst; das Ping-Budget leitet sich aus dem Modellpreis ab und stoppt von selbst. Anbieter ohne Keepalive-Regel werden übersprungen.

## Fehlersuche

**Die Rechnung übersteigt die Schwelle.** Die Prüfung nutzt aufgelaufene Kosten, kein Kostenvoranschlag für die nächste Anfrage. Senke die Schwelle,
verringere Ausgabegrenzen und sieh dir Tool-Folgeaufrufe und getrennte Dienste an. Nutze sie nicht als Abrechnungsobergrenze beim Anbieter.

**Der Tap nutzt ein anderes Modell als erwartet.** Prüfe die aufgelöste Rolle mit `/role` und `/info`. Das Modellprofil einer Manifest-Rolle kann
`[taps]` überschreiben und `--model` beide. Tap-Zuordnungen akzeptieren nur Modellnamen als Strings.

**Es gibt keinen Kontoverbrauch.** Führe `octomind login` erneut aus, wenn `/usage` meldet, du seist nicht angemeldet. Eigene Anbieterschlüssel können
Sitzungen ohne Octomind-Konto betreiben, ihre Kontorechnungen liegen aber außerhalb dieses Befehls.

**Keepalive erzeugt keine Pings.** Er braucht einen zulässigen Anbieter, einen nutzbaren Gesprächsschnappschuss und genug Leerlauf vor dem festen
Abbruchzeitpunkt. Ihn zu aktivieren garantiert weder Cache-Treffer noch Ersparnis; vergleiche echte Sitzungsberichte.

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [Rollen](../usage/06-roles.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Komprimierung und Cache-Keepalive](../usage/08-compression.de.md)
- [Lokale Tools](../usage/17-local-tools.de.md)
- [Anbieter](../usage/04-providers.de.md)
