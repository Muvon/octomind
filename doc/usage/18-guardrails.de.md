# Guardrails: sichere Richtlinien, Hooks und Validatoren für KI-Agenten

Mit `.agents/guardrails.toml` setzt du Leitplanken für KI-Agenten: Sitzungseingaben umformen, passende Tool-Aufrufe ablehnen und
Feedback-Skripte ausführen. Diese Anleitung richtet sich an Projektautoren, die solche Regeln konfigurieren und ihre Ausführungsgrenzen prüfen.

Für semantische Prüfungen gegen die Anfrage des Nutzers hat das Plugin Besydr eine Tool-Zulassungsprüfung (standardmäßig an). Sie läuft
vor der Tool-Ausführung; siehe [Besydr-Plugin](14-supervisor.de.md) und [Mechanik von Besydr](https://besydr.com/docs/mechanics).

## Loslegen

Lege aus der Projektwurzel ein Skript zur Eingabeumformung an:

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

Füge diesen Eintrag in `.agents/guardrails.toml` ein (Datei anlegen, falls sie fehlt):

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

Starte eine neue Sitzung, um ihn zu laden:

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

Die Pipe stellt die Regel der Eingabe voran. Die Beispiele unten sind Alternativen oder Ergänzungen zu dieser Datei; kombiniere nicht mehrere
Auffang-Pipes, denn eine Nachricht darf höchstens auf eine passen. Die Skriptbeispiele setzen Unix und den genannten Interpreter voraus; mache jede
Datei nach dem Speichern ausführbar. `command` und `script` sind Pfade zu ausführbaren Dateien, keine Shell-Befehlsstrings mit Argumenten.

## Überblick

| Abschnitt | Phase | Was er tut | Wirkung |
|---|---|---|---|
| `[[pipe]]` | Vor dem Modell | Nutzereingabe umformen oder prüfen, bevor das Modell sie sieht | Exit ungleich null → harter Stopp; stdout ersetzt die Nutzernachricht |
| `[[guard]]` | Vor dem Aufruf | Ein Tool blockieren | Künstliches Fehlerergebnis ans Modell |
| `[[hook]]` | Nach dem Ergebnis | Skript gegen das Tool-Ergebnis ausführen | Exit ungleich null → stdout des Skripts in die Sitzungs-Inbox (als vom System verwaltetes Feedback bei einer folgenden Anfrage) |
| `[[validator]]` | Zugende | Skript nach der letzten Nachricht des Assistant ausführen | Exit ungleich null → in `<validation>` verpacktes stdout in die Sitzungs-Inbox |

Alle vier stehen in derselben Datei. Nichts ist Pflicht; ohne Datei gibt es keine selbst verfassten Regeln. Ein Plugin kann für eine Sitzung weitere
registrieren; Octomind hängt sie hinter die eigenen (siehe [Häufige Fragen](#häufige-fragen)).

**Wer stoppen und wer nur anstupsen kann:** nur `[[pipe]]` und `[[guard]]` können *blockieren* — eine Pipe stoppt die Nachricht, bevor das Modell sie
sieht, ein Guard stoppt einen Tool-Aufruf vor dem Lauf. `[[hook]]` und `[[validator]]` können nur *anstupsen*: ihr Feedback macht das Tool-Ergebnis
nicht rückgängig; sie legen eine Nachricht in die Inbox, die das Modell im nächsten Zug liest.

## Ort der Datei

`<workdir>/.agents/guardrails.toml` — bei jedem Sitzungsstart frisch geladen. Parse-Fehler landen auf stderr und zählen als keine eigenen Regeln;
eine kaputte Datei bringt eine interaktive Sitzung nie zum Absturz. Ein Lauf, den niemand beantworten kann (Eingabe per Pipe oder `--format`, mit
oder ohne `--daemon`), startet stattdessen nicht, mit Parse-Fehler und Exit ungleich null, damit er nie ohne die Regeln läuft, die er durchsetzen
sollte.

Regeln und Laufzeitverlauf gelten je Sitzung. Änderungen werden nicht im Betrieb neu geladen. Starte eine neue Sitzung, um Regeln neu zu laden und
den Verlauf zurückzusetzen.

Die Skripte einer Regel werden mit den Regeln als Schnappschuss genommen: ihr Inhalt wird beim Laden gelesen, und jeder Lauf führt diesen Inhalt aus
einer privaten Kopie im Octomind-Datenverzeichnis (`<data>/guardrails/`) aus, nicht die Datei im Arbeitsverzeichnis. Änderst du mitten in der Sitzung
ein Pipe-, Hook- oder Validator-Skript, läuft die Regel unverändert weiter; die Änderung greift beim nächsten Neuladen. So kann der Agent eine Regel
auch nicht durch Umschreiben ihres Skripts ändern oder abschalten. Ein beim Laden fehlendes Skript wird nicht aufgegriffen, wenn es später in der
Sitzung erscheint.

Weil `$0` auf die private Kopie zeigt, muss ein Skript, das Dateien neben sich lädt, `$OCTOMIND_SCRIPT_DIR` (Verzeichnis des Originals) statt
`dirname "$0"` nutzen. Relative Pfade zum Arbeitsverzeichnis funktionieren weiter: `cwd` bleibt das Arbeitsverzeichnis der Sitzung.

## Abgleich-DSL

Genutzt in `match` (Guards, Hooks) und in `when`-Einträgen (Guards, Validatoren):

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = der exakte Name der MCP-Fähigkeit, aufgelöst aus Tap-Manifesten oder dem Laufzeit-Overlay (z. B. `shell`, `filesystem-read`, `filesystem-write`). Verglichen wird auf Gleichheit, nicht als Präfix oder unscharf: ein Tool- oder Servername wirkt nur, wenn er zugleich der exakte Name der aufgelösten Fähigkeit ist. Tools ohne besitzende Fähigkeit passen nie.
- **Regex auf das ganze Argument-JSON** = das Parameterobjekt des Aufrufs als JSON serialisiert, dann abgeglichen. Für Muster über beliebige Argumente.
- **argumentbezogen** = Regex nur auf den Wert dieses Arguments. String-Argumente direkt (ohne Anführungszeichen); Arrays, Objekte und Zahlen gegen ihre JSON-Form. Beispiel: `paths=secret` passt auf `paths=["a","b/secret.env"]`, weil der Heuhaufen `["a","b/secret.env"]` wird.

> **Zwei Namensräume, ein Wort.** „capability“ kommt an drei Stellen mit **zwei Bedeutungen** vor, also Vorsicht:
> - In Zielen von `match` / `when` und in der Hook-Nutzlast (Feld `capability` / Variable `OCTOMIND_CAPABILITY`) heißt es **Fähigkeitsname** — die aufgelöste Tap-Fähigkeit, der das Tool gehört (z. B. `shell`, `filesystem-read`).
> - In `[[guard]] has` heißt es **MCP-Servername** — der Name eines für die Rolle aktiven Eintrags `[[mcp.servers]]` (z. B. `core`, `runtime`, `orchestration`, `filesystem`). Das sind *keine* Fähigkeitsnamen; `has = "filesystem-read"` wirkt also nur, wenn es auch ein konfigurierter Servername ist.

### Wie ein Tool-Aufruf zu einer Fähigkeit aufgelöst wird

Ziele von `match` / `when` und der Wert `capability`/`OCTOMIND_CAPABILITY` der Hooks nutzen alle einen **Fähigkeitsnamen**. Octomind löst das Paar
`(server, tool)` eines Aufrufs so auf:

1. **Zuerst statische Tap-Manifeste** — eine Map `(server, tool) → capability` wird aus den `allowed_tools` jeder installierten Fähigkeit gebaut. Eine Fähigkeit „besitzt“ ein Tool, wenn `allowed_tools` `server:tool` (exakt) oder `server:*` (Platzhalter) listet. Exakte Einträge gehen `server:*` vor; der zuerst gefundene Besitzer hat je Map Vorrang.
2. **Fallback: Laufzeit-Overlay** — von Laufzeit-Aktivierung beigesteuerte Tool-Extras statischer Server werden als Nächstes mit exakten Tool-Namen geprüft.
3. **Kein Besitzer → kein Treffer.** Ein Tool ohne Eintrag löst zu keiner Fähigkeit auf und kann kein DSL-Ziel treffen. Direkt konfigurierte Tools können trotzdem einen Besitzer haben, wenn eine installierte Fähigkeit ihr Paar `(server, tool)` deklariert.

Der Fähigkeitsname etwa des Tools `view` ist also die Tap-Fähigkeit, die `filesystem:view` (oder `filesystem:*`) in `allowed_tools` führt — nicht der
Servername `filesystem`. `/mcp full` zeigt Server- und Tool-Namen, nicht die aufgelöste Besitz-Map. Sieh dir die Anbieterdateien installierter
Fähigkeiten an und zur Live-Beobachtung den Wert `capability` der Hook-Nutzlast. Der Hook unten funktioniert ohne `match`-Filter, auch für lokale
Tools ohne Besitzer:

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

Führe ihn mit `/loglevel debug` aus und mache einen Tool-Aufruf. Dieses Diagnoseskript endet mit 1, damit der Hook-Runner stderr protokolliert; sein
leeres stdout verhindert Inbox-Feedback. Entferne den Diagnose-Hook danach.

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## `when`-Bedingungen (Liste mit Vorzeichen)

Genutzt von `[[guard]]` (Verlauf der ganzen Sitzung) und `[[validator]]` (Verlauf seit dem letzten Lauf). Jeder Eintrag ist ein DSL-Ziel mit
Vorzeichen:

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = mindestens ein passender Aufruf im relevanten Verlaufsfenster.
- `-target` = kein passender Aufruf im relevanten Verlaufsfenster.

Alle `when`-Einträge sind UND-verknüpft. Der Verlauf ist das Aufrufprotokoll der erlaubten Aufrufe, vor der Ausführung erfasst; blockierte kommen
nicht hinein, ein späterer Tool-Fehler löscht einen erlaubten Aufruf nicht.

## Guardrail `pipe`: Eingabeumformung vor dem Modell

Führt ein passendes Skript auf der rohen Nutzereingabe aus, **bevor das Modell sie sieht**. Das Skript bekommt die Nachricht auf stdin; sein stdout
ersetzt die Nachricht ans Modell. Exit ungleich null ist ein harter Stopp — die Nachricht geht nicht ans Modell und ein Fehler wird gezeigt.

Höchstens ein `[[pipe]]` darf je Nutzernachricht passen; mehrere Treffer sind ein Fehler.

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### Semantik

- Bei jeder Nutzernachricht ausgewertet (nach Filtern).
- Reihenfolge der Filter (billigste zuerst): `roles` → `when` → `match`.
- Höchstens eine Pipe darf je Nachricht passen. Passen zwei oder mehr, wird ein Fehler gezeigt und nichts ans Modell gesendet.
- Die Pipe läuft im Arbeitsverzeichnis der Sitzung.
- Timeout beim Warten auf Ausgabe: 300 Sekunden (wie Hooks und Validatoren); stdin wird gleichzeitig geschrieben.

### Felder

| Feld | Typ | Erforderlich | Hinweise |
|---|---|---|---|
| `name` | string | ja | Kennung, in Fehlermeldungen und als Variable `PIPE_NAME` |
| `command` | path | ja | Skriptpfad, relativ zum Arbeitsverzeichnis (oder absolut) |
| `match` | regex | nein | Regex auf den Text der Nutzernachricht; leer = alle Nachrichten |
| `when` | enum | nein | `"first"` (nur erste Nachricht) oder `"any"` (Standard, jede) |
| `roles` | list of strings | nein | Rollenfilter; ein Eintrag passt exakt auf das Tag des laufenden Agenten oder nennt seinen Namensraum (Teil vor `:`). `developer` passt auf `developer` und `developer:acme`; `developer:acme` nur auf diese Variante; `developer:default` ist `developer` |

### Skriptvertrag

| Kanal | Nutzung |
|---|---|
| **cwd** | Arbeitsverzeichnis der Sitzung |
| **stdin** | roher Text der Nutzernachricht |
| **env** | `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR`, `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` |
| **stdout** | ersetzt die Nutzernachricht (unverändert, ohne Trimmen) |
| **stderr** | auf Debug-Stufe protokolliert; im Ablehnungsfehler bei Exit ungleich null genutzt |
| **exit 0** | stdout wird die neue Nutzernachricht |
| **exit ≠ 0** | harter Stopp — Fehler gezeigt, Nachricht nicht ans Modell |
| **timeout** | 300 s; beendet → harter Stopp |

### Umgebungsvariablen

| Variable | Beschreibung |
|---|---|
| `OCTOMIND_ROLE` | aktuelle Sitzungsrolle (z. B. `developer`) |
| `OCTOMIND_WORKDIR` | Pfad des Arbeitsverzeichnisses |
| `OCTOMIND_SCRIPT_DIR` | Verzeichnis des Originalskripts (`$0` ist die Schnappschusskopie) |
| `PIPE_NAME` | das Feld `name` des `[[pipe]]`-Eintrags |
| `PIPE_RUN_COUNT` | wie oft diese Pipe in der Sitzung aufgerufen wurde (ab `1`) |
| `SESSION_MESSAGE_COUNT` | wie oft die Pipe-Verarbeitung durchlaufen wurde, einschließlich des aktuellen Versuchs, auch wenn keine Pipe passt oder er abgelehnt wird; keine Zahl der Slash-Befehle |

### Beispiel: Eingabeformat prüfen

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

Speichere dies als `scripts/validate-input.sh` und führe `chmod +x scripts/validate-input.sh` aus:

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

Mit dieser Pipe anstelle der aus dem Schnellstart versuche:

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

Bekannte Slash-Befehle werden getrennt verteilt; mit einer Pipe kannst du `/exit` oder `/done` nicht verbieten.

### Beispiel: erste Nachricht mit Kontext anreichern

Nutze das Schnellstart-Skript mit dieser Pipe anstelle des Auffang-Eintrags:

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` — Ablehnungsregeln vor dem Aufruf

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### Semantik

- In Deklarationsreihenfolge ausgewertet; **der erste Treffer hat Vorrang**.
- Alle Bedingungen sind UND-verknüpft. Die Regel greift nur, wenn:
  - das `match`-Ziel den aktuellen Aufruf trifft, UND
  - jeder `has`-Eintrag der Name eines MCP-**Servers** der zusammengeführten Rollenkonfiguration ist, UND
  - jeder `when`-Eintrag gegen das Aufrufprotokoll der Sitzung erfüllt ist.
- **`has` nutzt MCP-Servernamen, keine Fähigkeitsnamen.** Geprüft wird gegen die für die aktuelle Rolle aktiven Einträge `[[mcp.servers]]` (z. B. `core`, `runtime`, `orchestration`, `filesystem`) — *nicht* gegen das Fähigkeitsvokabular von `match`/`when`. Gelesen werden die Servernamen der zusammengeführten Konfiguration; eine Live-Verbindung wird nicht geprüft und nicht jeder dynamisch registrierte Server erfasst.
- Greift die Regel, wird der Aufruf **blockiert**, bevor der Ausführer läuft. Das Modell bekommt einen künstlichen Tool-Fehler: `[guardrail] <message>`.

### Felder

| Feld | Typ | Erforderlich | Hinweise |
|---|---|---|---|
| `match` | DSL target | ja | der zu treffende Aufruf |
| `has` | string or list | nein | Filter auf konfigurierte MCP-**Server**namen (z. B. `core`, `filesystem`); leer = kein Filter. Kein Fähigkeitsname. |
| `when` | list of `+/-target` | nein | Verlaufsfilter; leer = kein Filter |
| `message` | string | ja | der Text, den das Modell sieht |

### Beispiel: gestufte Shell-Richtlinie

Diese Beispiele setzen installierte Fähigkeiten namens `shell` und `filesystem-read` als Besitzer der Tools voraus und, wo `has` genutzt wird,
einen konfigurierten Server `filesystem`. Sie treffen den wörtlichen Argumenttext, nicht die Shell-Semantik; sie decken nicht jeden gleichwertigen zerstörerischen Befehl ab.

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` prüft, dass der MCP-Server `filesystem` in der zusammengeführten Rollenkonfiguration steht; `when = ["-filesystem-read"]` prüft, dass die
*Fähigkeit* `filesystem-read` in dieser Sitzung noch nicht genutzt wurde — zwei Namensräume, die zusammenarbeiten.

### Performance

Guards werden **gebündelt, in Ankunftsreihenfolge und vor jedem Tool-Start** ausgewertet. Jeder erlaubte Aufruf wird ins Sitzungsprotokoll
geschrieben, sodass der nächste Aufruf desselben Stapels ihn per `when` sieht, noch bevor der frühere ausgeführt oder erfolgreich war. Blockierte
Aufrufe erreichen den Ausführer nie — keine Zeit geht verloren.

---

## `[[hook]]` — Skripte nach dem Ergebnis

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### Semantik

- Feuert nach jedem Tool-Ergebnis, nachdem der gewöhnliche Tool-Stapel fertig ist und vor Kürzen/Verdichten und Übergabe ans Modell.
- Alle passenden Hooks feuern (nicht nur der erste). Mehrere Hooks ergänzen sich.
- Bei durch Guardrails blockierten Tools übersprungen — ihr künstliches Ergebnis ist kein echtes.
- Das Skript läuft mit dem Tool-Kontext auf stdin und in der Umgebung. Exit 0 = nichts; Exit ≠ 0 = stdout in die Sitzungs-Inbox (als vom System verwaltetes Feedback bei einer folgenden Anfrage). stdout wird zuerst getrimmt; ist es danach leer, wird auch bei Exit ungleich null nichts eingereiht.

### Felder

| Feld | Typ | Erforderlich | Hinweise |
|---|---|---|---|
| `match` | DSL target | nein | Aufruffilter; leer bzw. nur Leerraum = jedes Tool (als kein Filter behandelt) |
| `result` | regex | nein | Regex auf den Ergebnistext; `result = ""` wird zu einer Regex, die alles trifft, (anders als `match`, das Leeres überspringt) und passt auf jedes Ergebnis, auch leere |
| `on` | enum | nein | `success`, `error` oder `any` (Standard) |
| `script` | path | ja | relativ zum Arbeitsverzeichnis oder absolut |

### Skriptvertrag

| Kanal | Nutzung |
|---|---|
| **cwd** | Arbeitsverzeichnis der Sitzung |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}` (`capability` = aufgelöster Fähigkeitsname oder `null`, wenn keine Fähigkeit das Tool besitzt) |
| **env** | `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS=1\|0`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | bei Exit ≠ 0 in die Sitzungs-Inbox; vorher getrimmt |
| **stderr** | bei Exit ungleich null auf Debug-Stufe protokolliert, nie eingefügt; stderr bei Exit 0 wird nicht protokolliert |
| **exit 0** | nichts |
| **exit ≠ 0** | getrimmtes stdout → Inbox; ist es leer, wird nichts eingereiht |
| **timeout** | 300 s; beendet → keine Einfügung |

### Beispiel: Cargo-Fehler nach jedem Build auswerten

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

Speichere dies als `.agents/hooks/cargo-summary.sh` (benötigt `jq`) und mache es ausführbar:

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

Dieser direkte Aufruf sollte die Diagnosemeldung ausgeben und mit 1 enden; er führt kein Cargo aus.

---

## `[[validator]]` — Skripte am Zugende

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### Semantik

- Feuert einmal am Ende des Assistant-Zuges (nachdem das Modell seine letzte Nachricht ohne weitere Tool-Aufrufe erzeugt hat).
- Cursor je Validator ins Aufrufprotokoll. `when` wird gegen `call_log[cursor..]` ausgewertet — also **Aufrufe seit dem letzten Lauf dieses Validators**. Beim Lauf rückt der Cursor auf `call_log.len()` vor.
- Alle Filter sind UND-verknüpft. Keiner gesetzt → feuert in jedem Zug (wie bei Skills).
- Guardrail-Validatoren laufen am Ende **jedes** Assistant-Zuges (nur gefiltert nach `roles`/`when`/`match`). Sie sind ein von den `validate`-Skripten der Skills getrenntes System und hängen **nicht** an `[skills].auto_validation` — das Flag steuert nur Skill-Validatoren.
- Bei Exit ≠ 0 wird stdout getrimmt, als `<validation validator="<name>">…</validation>` verpackt und in die Sitzungs-Inbox gelegt. Ist stdout danach leer, wird auch bei Exit ungleich null nichts eingereiht.

### Felder

| Feld | Typ | Erforderlich | Hinweise |
|---|---|---|---|
| `name` | string | ja | eindeutige Kennung für Cursor und XML-Tag |
| `match` | regex | nein | gegen den Text der letzten Assistant-Nachricht |
| `when` | list of `+/-target` | nein | Verlaufsprüfung gegen den Ausschnitt seit dem letzten Lauf |
| `roles` | list of strings | nein | Rollenfilter; ein Eintrag passt exakt auf das Tag des laufenden Agenten oder nennt seinen Namensraum (Teil vor `:`). `developer` passt auf `developer` und `developer:acme`; `developer:acme` nur auf diese Variante; `developer:default` ist `developer` |
| `script` | path | ja | relativ zum Arbeitsverzeichnis oder absolut |

### Reihenfolge der Filter (billigste zuerst)

1. **Rollenfilter** — den Validator ganz überspringen, wenn kein Listeneintrag zur Sitzungsrolle passt.
2. **`when`-Filter** — Aufrufprotokoll ab dem Cursor dieses Validators schneiden und `+used / -unused` prüfen.
3. **`match`-Regex** — Regex über den Text der letzten Assistant-Nachricht.

Nur Validatoren, die alle drei Filter passieren, starten ihr Skript. Der Cursor rückt vor, **wenn die asynchrone Ausführungsaufgabe eingeplant
wird**, bevor der Erfolg des Prozessstarts feststeht. Ein Startfehler, Timeout oder Exit ungleich null verbraucht dieses Verlaufsfenster trotzdem.

### Skriptvertrag

| Kanal | Nutzung |
|---|---|
| **cwd** | Arbeitsverzeichnis der Sitzung |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`, `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | getrimmt, bei Exit ≠ 0 verpackt + in die Inbox |
| **stderr** | bei Exit ungleich null auf Debug-Stufe; stderr bei Exit 0 wird nicht protokolliert |
| **exit 0** | nichts |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → Inbox; ist stdout nach dem Trimmen leer, wird nichts eingereiht |
| **timeout** | 300 s |

`triggered_by` listet die Aufrufe des Ausschnitts seit dem letzten Lauf, die ein `+used`-Ziel trafen. Hat der Validator keine `+used`-Ziele, enthält es
stattdessen **jeden** Aufruf des Ausschnitts — alles seit seinem letzten Lauf —, sodass ein immer aktiver Validator trotzdem das ganze Fenster sieht.

### Beispiel: nach Änderungen zum Prüfen anstupsen

Der Verlauf kann nicht belegen, dass Tests bestanden: die negative Shell-Bedingung unten bedeutet, dass kein passender Aufruf versucht wurde, nicht
dass kein erfolgreicher Lauf stattfand. Das Skript bittet das Modell, die Prüfanweisungen des Nutzers zu beachten.

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

Speichere dies als `.agents/validators/remind-tests.sh` und mache es ausführbar:
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### Beispiel: immer aktive Antwortprüfung

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

Ohne Filter läuft er an jedem Zugende über den gemeinsamen Antwortweg. Speichere dieses vollständige Skript als
`.agents/validators/validation-statement`:

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

Diese direkte Prüfung gibt Feedback aus und endet mit 1; nimm eine Validierungsaussage auf, um Exit 0 zu bekommen. Guardrail-Validatoren haben keinen
Deckel `[skills].max_retries`, entwirf die Skripte also so, dass sie kein Feedback mehr ausgeben, sobald das Problem behoben ist.

---

## Wie der Verlauf funktioniert (Aufrufprotokoll)

Für gewöhnliche Tool-Stapel führt die Sitzung ein einziges geordnetes Aufrufprotokoll: `Vec<(capability, params)>`. Jeder **erlaubte** Tool-Aufruf
wird vor der Ausführung angehängt, bleibt also im Verlauf, auch wenn das externe Tool später einen Fehler meldet. Blockierte Aufrufe werden nicht
erfasst, weil sie nie laufen.

- Das `when` von `[[guard]]` liest das ganze Protokoll (Verlauf der Sitzung).
- Das `when` von `[[validator]]` liest `log[cursor..]` mit eigenem Cursor je Validator.
- `[[hook]]` nutzt kein `when` — es ist eine Reaktion je Ergebnis.

Diese Bedingungen verfolgen versuchte Aufrufe, nicht Ergebnisse. Eine Bedingung `+shell(command=cargo test)` kann durch einen fehlschlagenden Test oder
einen früheren erlaubten Aufruf desselben Stapels erfüllt werden. Stelle Erfolg mit echten Skriptprüfungen oder Tool-Ergebnissen fest.

Die Aktion `capability` von `tap` als Einzelaufruf der Hauptsitzung läuft inline. `[[guard]]`-Regeln gelten für sie, und sie kommt
ins Aufrufprotokoll, `[[hook]]`-Skripte laufen für sie aber nicht. Guardrails sind keine vollständige Prozess- oder
Dateisystem-Sandbox.

---

## Ausführungsreihenfolge

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## Inbox-Routing

Einfügungen von Hooks und Validatoren landen in der **Sitzungs-Inbox** — derselben Warteschlange, die Skill-Validatoren, geplante Nachrichten,
Webhooks usw. nutzen. Die Sitzungsschleife leert die Inbox vor der nächsten API-Anfrage. Jedes Skript mit Exit ungleich null und nicht leerem
getrimmtem stdout erzeugt einen Inbox-Eintrag; die Einträge werden in Einreihungsreihenfolge geleert.

Von Guardrails ausgegebene Quellarten der Inbox (das Feld `source_kind` in JSONL-/WebSocket-Ausgabe):

| Quelle | Wann |
|---|---|
| `guardrail_hook` | ein `[[hook]]`-Skript endete ungleich null (mit nicht leerem getrimmtem stdout) |
| `guardrail_validator` | ein `[[validator]]`-Skript endete ungleich null (mit nicht leerem getrimmtem stdout) |

Mit diesen Werten unterscheidest du Guardrail-Einfügungen von den anderen Quellen derselben Warteschlange — `skill_validator`, `schedule`, `monitor`,
`background_job`, `webhook`, `tap_run`, `skill` und `inject`. Filtere den JSONL-/WebSocket-Strom nach `source_kind`, um nur Guardrail-Ausgaben zu sehen. Das
vollständige Schema der strukturierten Ausgabe steht unter [WebSocket-Server](../integration/01-websocket-server.de.md).

---

## Tipps zum Schreiben

- **Erst großzügig, mit der Zeit enger.** Ein falsches `[[guard]]` blockiert echte Arbeit; ein falsches `[[validator]]` nörgelt nur. Bevorzuge beim Iterieren Validatoren.
- **Nutze `+used / -unused` für bedingte Regeln, nicht getrennte `[[guard]]`s.** Zwei Regeln mit `when` sind klarer als drei ohne Verlauf.
- **Halte Skripte schnell.** Hook- und Validator-Skripte laufen synchron an der Zuggrenze; ein 30-Sekunden-Skript ist eine 30-Sekunden-Pause. Der Timeout von 300 s ist eine Absicherung, kein Ziel.
- **stdout = die Meldung, stderr = Debugging.** Fügst du Rauschen ein, verbraucht es Modellkontext und kann eine weitere Antwort auslösen. Feedback ist vom System verwaltet, keine neue Nutzeranweisung. Sei präzise.
- **Prüfe zuerst das Skriptverhalten.** Nutze die direkten stdin-Beispiele oben und beobachte dann echte Einfügungen in der Sitzung. Zum Beispiel mit installiertem Validator für die Validierungsaussage:

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

Das prüft Feedback-Ereignisse, nicht ob ein Guard ein Tool ablehnte. Guards liefern Tool-Fehler statt eingefügter Hook- bzw. Validator-Ereignisse, und
die Tool-Wahl des Modells kann variieren.

---

## Unterschiede zu Skills

| | Skill-Validatoren (`programming-rust` usw.) | Guardrails (`[[validator]]`) |
|---|---|---|
| Quelle | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml` (Projekt) |
| Auslöser | aktiver Skill plus aktivierte Validierung | in der Guardrails-Datei deklariert |
| Zustand | automatische Skill-Aktivierung | Cursor je Validator ins Aufrufprotokoll |
| Filter | immer, wenn der Skill aktiv ist | `roles` + `when` + `match` |
| Hängt an `[skills].auto_validation` | ja — das Flag schaltet `validate`-Skripte der Skills | nein — Guardrail-Validatoren laufen immer am Zugende |
| Verpackung | `<validation skill="…">` | `<validation validator="…">` |

Sie teilen Inbox-Weg und das Muster der Aktivierung durch Fehlschlag, liegen aber auf verschiedenen Ebenen — Skills sind projektübergreifend
wiederverwendbar, Guardrails sind projektlokale Richtlinien.

## Häufige Fragen

**Warum wurde die Regel nicht geladen?** In einer interaktiven Sitzung deaktiviert ein Parse-Fehler die ganze eigene Datei (nicht interaktive Läufe
starten stattdessen nicht). Prüfe TOML-Syntax, Regex-Escaping, `when`-Einträge mit Vorzeichen und eindeutige Pipe- bzw. Validator-Namen. Starte eine
neue Sitzung und sieh dir die Debug-Ausgabe an:

```bash
octomind config --log-level debug
octomind run developer
```

**Warum passt eine Ablehnungsregel nicht?** Ihr Ziel ist ein aufgelöster Fähigkeitsname, kein Tool-Name. Nutze den Besitz-Hook oben; Tools ohne
Besitzer brauchen einen ungefilterten Hook oder einen anderen Mechanismus. `has` prüft die Server der Konfiguration, und ein `roles`-Filter passt auf
das Tag des Agenten oder seinen Namensraum.

**Warum fehlt das Skript-Feedback?** Hooks und Validatoren fügen nur nicht leeres stdout bei Exit ungleich null ein. Timeout oder Startfehler fügen
kein Reparatur-Feedback ein. Prüfe Ausführbar-Rechte und Skriptpfad. Das direkte Kind wird beim Timeout beendet; das Aufräumen von Unterprozessen ist
nicht garantiert.

**Überschreiben erzeugte Regeln diese Datei?** Nein. Ein Plugin kann Regeln für eine Sitzung registrieren, und Octomind hängt sie hinter die eigenen.
Das Plugin Besydr macht das für seine erzeugten Regeln, die standardmäßig an sind; verwalte sie mit seinem Befehl `/learning evolution`. Siehe
[Lernen](13-learning.de.md).

## Quellenverweise

| Bereich | Quelle |
|---------|--------|
| Dateischema und Abgleich | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| Sitzungszustand, Besitz, Verlauf | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| Pipe-Ausführung | [src/session/pipe.rs](../../src/session/pipe.rs) |
| Hooks und Validatoren | [src/session/hooks.rs](../../src/session/hooks.rs) |
| Stapelreihenfolge und Inbox-Routing | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs), [src/session/inbox.rs](../../src/session/inbox.rs) |
| Von Plugins registrierte Regeln | [src/session/guardrails.rs](../../src/session/guardrails.rs) (`sync_plugin_rules`) |

## Siehe auch

- [Skills](15-skills.de.md)
- [Lokale Tools](17-local-tools.de.md)
- [Token-Effizienz](16-token-efficiency.de.md)
- [Lernen über Sitzungen](13-learning.de.md)
- [WebSocket-Server](../integration/01-websocket-server.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
