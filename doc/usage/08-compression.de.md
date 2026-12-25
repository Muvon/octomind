# Kontextkomprimierung und Verwaltung des Kontextfensters

Konfiguriere und prüfe die Kontextkomprimierung, die das Kontextfenster langer Octomind-Sitzungen automatisch und an Aufgabengrenzen verdichtet. Ein Durchlauf der Komprimierung heißt `fold`. Diese Anleitung erklärt auch den behaltenen Kontext und die Wiederherstellung aus dem Archiv.

## Loslegen

Die Komprimierung ist standardmäßig bei `120000` Token aktiv. Starte eine Sitzung und sieh dir mit `/info` ihren Kontext an; nutze `/done`, wenn du
eine Aufgabe fertig hast und ihren Verlauf vor der nächsten komprimieren willst:

```bash
octomind run
```

```text
/info
/done
/info
```

## Überblick

Wachsen Sitzungen, steigen die Token-Kosten, und die Kontextfenster füllen sich. Das Komprimierungssystem:

1. Überwacht den Token-Verbrauch gegen konfigurierbare Schwellen
2. Entscheidet, ob Komprimieren Geld sparen würde (cache-bewusste Wirtschaftlichkeit)
3. Fasst ältere Wortwechsel in einer von der KI erzeugten Zusammenfassung zusammen und fügt die neueste Absicht wieder ein
4. Behält kritisches Wissen über Komprimierungen hinweg

Zwei verwandte Funktionen arbeiten neben der automatischen Komprimierung:

- **Die Kontextobergrenze** — der niedrigere Wert aus `max_session_tokens_threshold` (Wurzelkonfiguration, Standard `300000`) und dem nutzbaren Fenster des
  Sitzungsmodells; das Erreichen ihres Sicherheitsabstands fordert eine erzwungene Komprimierung an (siehe [Die harte Obergrenze](#die-harte-obergrenze)).
- **Cache-Keepalive** — ein optionales Teilsystem, das den Prompt-Cache im Leerlauf warm hält (siehe
  [Cache-Keepalive](#cache-keepalive-konfigurieren)).

## Konfiguration

```toml
# Root config field — the user half of the hard compression ceiling (0 = model window only)
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000

# The baseline compression trigger, in absolute tokens (0 = compression disabled).
# Depth is NOT configured — it is computed per cycle from the measured session
# growth rate and the context ceiling.
threshold = 120000
plan = true

[compression.model]
name = "openai:gpt-5.6-luna"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

Das Beispiel nutzt eine ausdrückliche Überschreibung des Komprimierungsmodells; ausgeliefert ist der Name `octohub:auto`.

| Feld | Ausgelieferter Standard | Zweck |
|-------|-----------------|---------|
| `compression.threshold` | `120000` | Weiche automatische Schwelle; `0` schaltet die automatische Komprimierung ab |
| `compression.idle` | `true` | Vor einer neuen Nachricht komprimieren, wenn der Prompt-Cache abgelaufen ist und das Geld spart |
| `compression.plan` | `true` | Einmal eine frühe Komprimierung erwägen, wenn ein Plugin einen Plan zur nächsten Aufgabe weiterschaltet |
| `compression.knowledge_retention` | `25` | Höchstzahl rollierender kritischer Wissenseinträge |
| `compression.analysis_findings_max_tokens` | `6000` | Budget für behaltene Ergebnisse; `0` schaltet den Kanal ab |
| `compression.attention.enabled` | `false` | PACT-Zusammenfassungen mit Zuordnung aktivieren |
| `compression.attention.validator` | `true` | Zuordnung der Zusammenfassung prüfen |
| `compression.attention.telemetry` | `true` | Lokale Diagnosen der Komprimierung schreiben |
| `compression.attention.governance.enabled` | `true` | Laufzeit-eigenen Governance-Kontext bewahren und prüfen |
| `compression.attention.governance.verify_hash` | `true` | Governance vor dem Festschreiben einer Komprimierung prüfen |

Der Abschluss einer Planaufgabe ist ein Zeithinweis, kein Befehl zum Komprimieren: die normalen Kosten-, Abkühl- und Sicherheitsprüfungen gelten weiter.
Ein interaktives Terminal zeigt einen Hinweis, wenn diese frühe Prüfung läuft; der Hinweis heißt nicht, dass komprimiert wurde. Das Beginnen, Ändern
oder Abschließen eines Plans fordert keine Komprimierung an. Setze `plan = false`, um die übliche automatische Richtlinie ohne diesen Hinweis zu
behalten; es ändert nicht, wie das Plugin Pläne verwaltet.

Um PACT-Zusammenfassungen mit Zuordnung zu aktivieren, setze diese Tabellen nach den skalaren `[compression]`-Feldern; ersetze vorhandene Tabellen,
statt sie doppelt zu definieren:

```toml
[compression.attention]
enabled = true
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Alle Felder stehen in der [Konfigurationsreferenz](../reference/03-config-reference.de.md#compression).

## Komprimierungsmodell

Octomind hat zwei dauerhafte Modellzwecke: das Hauptmodell `[model]` und `[compression.model]`. Das Komprimierungsprofil übernimmt sowohl die
Entscheidung als auch die Zusammenfassung; es ist kein dritter Modellzweck. Das ausgelieferte Profil nutzt `octohub:auto`, und weggelassene
Überschreibungsfelder erben von `[model]`.

## Cache-Keepalive konfigurieren

Gehst du weg, nachdem die KI geantwortet hat, oder läuft ein langes Tool, zählt die TTL des Prompt-Caches herunter, und der nächste Zug kann den
Cache verfehlen. Das Cache-Keepalive sendet Vorwärm-Pings (`max_tokens: 0`, nur Cache-Lesen, keine Ausgabe) gegen einen eingefrorenen Snapshot des
Gesprächs. Setze dieses Wurzelfeld vor alle Tabellenköpfe:

```toml
cache_keepalive_enabled = true  # opt in; shipped default is false
```

- Gepingt werden nur Modelle, deren Anbieter eine Keepalive-Richtlinie liefert; andere überspringt die Laufzeit.
- Über `octohub:` entscheidet der Hub je Lane: ein Ping geht nur an den Anbieter, der das Gespräch bediente, und eine Lane (ein Weg zu einem Modellanbieter), die sich nicht
  vorwärmen lässt, antwortet mit null Lesen und null Kosten, was das Warmhalten beendet. Braucht octohub >= 0.16.3.
- Das **Ping-Intervall ist 0,9 × die TTL der neuesten Cache-Marke** (270s beim 5m-Gesprächscache), kein Konfigurationswert.
- Wie viele Pings eine Wartezeit bekommt, ergibt sich aus dem Preis, nicht aus einem Konfigurationswert. Ein Ping kostet ein Cache-Lesen des Prompts;
  den Cache verfallen zu lassen kostet das Neuschreiben des Gesprächsendes (Tools und System-Prompt bleiben auf ihrem 1h-Cache warm). Der n-te Ping
  wird nur gesendet, solange die Chance, dass die Wartezeit im nächsten Intervall endet, größer ist als Pingkosten / gespartes Neuschreiben. Diese
  Chance wird je Sitzung aus den eigenen Wartezeiten gelernt — Antworten, Hintergrundarbeit (Tap-Läufe, Shell- oder Agentenjobs) und Tool-Läufe
  getrennt, neuere stärker gewichtet, abgebrochene (Exit, Trennung) eingeschlossen. Pings laufen nie länger als die bisher längste Wartezeit der
  Art; die erste längere bezahlt ein Neuschreiben und verlängert den Rekord. Jedes Budget bleibt in der Skiverleih-Grenze
  `(cache_write − cache_read) / cache_read × tail share`; bis drei Wartezeiten einer Art gemessen sind, ist es auf zwei Pings gedeckelt.
- Ein bekanntes geplantes Aufwachen wird genau dann überbrückt, wenn bezahlbar.
- Kein Ping, wenn die nächste Anfrage das Gespräch ohnehin komprimiert oder kürzt: der gecachte Prompt würde nicht erneut gelesen.
- Ein Ping, der den Cache verfehlt, stoppt das Warmhalten.
- Ein vom Anbieter ratenbegrenzter Ping (HTTP 429) stoppt das Warmhalten für diese Wartezeit: das Kontingent teilt man mit den echten Anfragen.
- Pings feuern nur, wenn der Snapshot tatsächlich eine gecachte Nachricht hat (sonst gibt es nichts warm zu halten).
- Jeder Ping wird nur den Sitzungskosten belastet; er zählt nicht als API-Aufruf oder als Prompt-Token.
- `/info` zeigt gesendete Pings, ihre Kosten und das letzte Budget mit seiner Grundlage (Kaltstart, gelernt, bekanntes Aufwachen, Präfix ersetzt).

## Überwachung

Mit `/info` siehst du die Komprimierungsstatistik. Beispielwerte nach drei Komprimierungen:

```text
compression
  runs               3 · 3 conversation
  messages removed   128
  tokens saved       45,000
  avg ratio          81.8%
```

- `runs` — Gesamtzahl, aufgeschlüsselt nach Art (nur gezeigt, wenn > 0).
- `messages removed` — kumulierte Zahl entfernter Nachrichten über alle Komprimierungen.
- `tokens saved` — kumulierte zurückgewonnene Token.
- `avg ratio` — eine sättigende Heuristik, `tokens_saved / (tokens_saved + 10000)` als Prozentsatz, kein wörtliches Komprimierungsverhältnis.

Wenn verfügbar, meldet der Block auch Input- und Output-Token, Durchsatz und Kosten des Komprimierungsmodells. Geldersparnis meldet er nicht;
Token-Ersparnis allein beweist nicht, dass eine Komprimierung Geld sparte.

## Komprimierung abstimmen

Beginne mit der ausgelieferten Schwelle. Unterbrechen Zusammenfassungen nützlichen Kontext zu oft, erhöhe sie:

```toml
[compression]
threshold = 100000
```

Die Obergrenze des Modellfensters begrenzt den verfügbaren Spielraum weiter. Um die automatische Komprimierung für kurze Sitzungen abzuschalten:

```toml
[compression]
threshold = 0
```

Das manuelle `/done` bleibt. Die letzte Prüfung der Kontextobergrenze kann eine zu große Anfrage trotzdem ablehnen.

## Fehlerbehebung

**Komprimierung löst nicht aus:**

- Prüfe, dass `compression.threshold` nicht null ist und tatsächlich überschritten wird.
- Ein `max_session_tokens_threshold` von null entfernt die konfigurierte Obergrenze; das nutzbare Modellfenster gilt weiter.
- Mit `/info` siehst du die aktuelle Token-Zahl gegen deine Schwellen.

**Komprimierung zu aggressiv:**

- Erhöhe `compression.threshold`; die Tiefe wird berechnet, und es gibt keinen Schlüssel `target_ratio`.

**Komprimierung verringert wiederholten Kontext nicht:**

- Überdenke das Profil `[compression.model]`, wenn es schlechte Zusammenfassungen liefert
- Erhöhe die Schwellen, um seltener zu komprimieren

**Der Kontext übersteigt weiter die Obergrenze:** Die Laufzeit deckelt zu große gespeicherte Tool-Ergebnisse, bevor sie für eine Komprimierung zahlt, und prüft
den materialisierten Kontext vor dem Senden erneut. Eine geschützte aktuelle Anfrage kann trotzdem zu groß sein. Kürze sie, verringere
Tool-Ausgaben oder wähle ein Modell mit mehr nutzbarem Kontext; die weiche Schwelle zu erhöhen, hilft nicht.

```text
/info
/loglevel debug
```

Debug-Logs erklären Zulässigkeit der Auslöselinie, Machbarkeit und Wirtschaftlichkeit der Komprimierung; `/info` zeigt die aufgelaufenen Ergebnisse.

## Komprimierungsreferenz

### Token-basierte Auslöser

Die Komprimierung wird zulässig, wenn der volle Kontext (Nachrichten + System-Prompt + Tool-Definitionen + Sicherheitsabstand) die
**Auslöselinie** übersteigt: `compression.threshold`, automatisch heruntergezogen, wenn das Modellfenster klein ist, sodass mindestens 5 API-Aufrufe
gemessenen Wachstums noch unter die Obergrenze passen.

Die Leerlauf-Komprimierung wartet nicht auf die Auslöselinie. Wenn du eine Nachricht sendest, nachdem der Prompt-Cache des
Sitzungsmodells abgelaufen ist, komprimiert Octomind zuerst, sofern das Geld spart. `compression.idle = false` oder
`threshold = 0` schaltet das ab.

**Berechnete Tiefe.** Wie tief jede Komprimierung geht, wird nicht konfiguriert. Der Regler wählt das Token-Ziel nach der Komprimierung direkt aus der
gemessenen Sitzungsdynamik:

```text
target_after = fire_line − runway × growth
```

- `growth` — gemessenes Wachstum des vollen Kontexts je API-Aufruf seit dem letzten Komprimierungs-Kontrollpunkt, inklusive Tool-Ergebnissen und
  Laufzeit-Einfügungen; vor der ersten Komprimierung das Lebenszeit-Wachstum mit dem Output-Wachstum als Untergrenze
- `runway` — die autonome Leiter je Zug, `5 × 2^consecutive_compressions`

Das Ziel wird zwischen tiefster und sanftester erreichbarer Größe geklemmt (das Verhältnis liegt immer in **[2.0, 16.0]**) und muss mindestens 5
API-Aufrufe Wachstum unter der Auslöselinie liegen — eine Komprimierung, die sofort wieder feuern würde, wird vor einem bezahlten Aufruf
verweigert. Die Wirkung: eine heiße Sitzung (hohes Wachstum, lange vorhergesagte Reichweite) komprimiert tief und kauft eine lange ruhige Phase; eine
auslaufende Sitzung kann eine sanftere Komprimierung bekommen.

(Das erzwungene `/done` überspringt den Regler und nutzt das sanfteste feste 2,0x — es ist eine Aufgabengrenze, also gibt es keine Sitzungsdynamik
auf die nächste Aufgabe zu projizieren; siehe [Erzwungene und automatische Komprimierung im Vergleich](#erzwungene-und-automatische-komprimierung-im-vergleich).)

### Die harte Obergrenze

Die Kontextobergrenze ist der niedrigere Wert aus `max_session_tokens_threshold` (Wurzelkonfiguration, Standard `300000`) und dem physischen Fenster des
Sitzungsmodells minus dem reservierten Antwortbudget (`max_tokens`). Bei aktiver automatischer Komprimierung wird sie einen Reichweitenabstand
früher **erzwungen** — wenn die Token-Zahl des vollen Kontexts plus 5 Aufrufe gemessenen Wachstums die Obergrenze erreicht (der Abstand gilt, sobald seit
der letzten Komprimierung mindestens 5 Aufrufe gemessen wurden; davor zählt nur die Obergrenze selbst) —, damit die nächsten Runden das Fenster nicht
überschießen. Eine erzwungene Komprimierung umgeht die Amortisationsschranke, die Fehler-Abkühlzeit und das Veto des Komprimierungsmodells, läuft inline und
nutzt das tiefste erlaubte Verhältnis (**16,0x**). Scheitert der Komprimierungsaufruf selbst innerhalb des Abstands, erscheint der Fehler an der Anfrage,
statt Runde um Runde wiederholt zu werden.

### Adaptive Auslöselinie und Reichweite

Innerhalb eines autonomen Zuges erhöht jede erfolgreiche Komprimierung `consecutive_compressions`. Die weiche Linie folgt
`ceiling − (ceiling − threshold) × 0.75^k` (jede Komprimierung gibt ein Viertel des noch verbleibenden Raums unter der harten Obergrenze hinzu), während
die gewünschte ruhige Reichweite `5 × 2^k` API-Aufrufen folgt: 5, 10, 20, 40 und so weiter. Ein echter neuer Nutzerzug setzt `k` zurück; auch das erzwungene
`/done` setzt es nach der Komprimierung zurück. Bezahlte Ablehnungen setzen eine Abkühlzeit, ohne die Linie anzuheben.

Vor der Deckelung auf die Obergrenze wird die Linie auf mindestens die letzte Marke nach Komprimierung plus fünf Aufrufe gemessenen Wachstums
angehoben. Diese Begrenzung kann sie unter die konfigurierte Schwelle ziehen. Ist der Bereich leer oder kann selbst eine Komprimierung mit `16.0x` nicht sinnvoll
unter der Linie landen, bricht der Auslöser ohne bezahlten Komprimierungsaufruf ab. Eine abgelehnte, gescheiterte, abgebrochene oder verworfene
Hintergrundkomprimierung setzt getrennt `fold_cooldown_until_call` für eine Reichweite; die harte Obergrenze umgeht diese Abkühlzeit.

### Amortisationsschranke

Hinter der Auslöselinie muss eine Komprimierung mehr sparen, als sie kostet. Es gibt zwei Fälle:

- **Echte Zuggrenze** (zwischen einer Nutzernachricht und ihrem ersten API-Aufruf): nach Zulässigkeits- und Machbarkeitsprüfung akzeptiert die
Wirtschaftlichkeitsschranke die Komprimierung ohne Amortisation.
- **Mitten im Zug**: die Komprimierung muss über die Arbeit amortisiert werden, die das Tempo der Sitzung vorhersagt.

```text
expected_calls = (median_calls_per_turn − calls_this_turn)⁺ + median_calls_per_turn × turns_seen
                 (never below calls_this_turn; first turn: calls_this_turn)
fold iff expected_calls ≥ runway
     and (current − target_after) × cache_read × expected_calls
         ≥ sent × folder_input + summary × folder_output + target_after × cache_write
```

- `median_calls_per_turn` kommt aus den letzten 16 abgeschlossenen echten Zügen (`turn_call_counts`); `turns_seen` ist die Zahl erfasster Züge in
  diesem begrenzten Verlauf, als Schätzung künftiger Arbeit.
- `runway` ist die autonome Leiter (5, 10, 20 … je aufeinanderfolgender Komprimierung im Zug), jede weitere Komprimierung in einem Zug braucht also einen
  längeren vorhergesagten Horizont.
- Die Auslöselinie selbst ist eine Leiter je Zug zur Obergrenze: die k-te erfolgreiche Komprimierung im Zug legt sie auf
  `ceiling − (ceiling − threshold) × 0.75^k`, einen Sicherheitsabstand unter der Obergrenze gedeckelt — ein einzelner langer Zug bekommt so
  120k → 165k → 199k → 224k Raum unter einer 300k-Obergrenze, statt an derselben Marke erneut zu komprimieren. Ein echter Nutzerzug setzt die Stufe zurück.
- Die Amortisationsrechnung nutzt die Abrechnung des Anbieters, wenn vorhanden, sonst vorsichtige interne Ersatzgewichte.
- `sent` wird als 45% des komprimierbaren Bereichs geschätzt; `summary` als dieser Bereich durch 16, bei nicht null durch das Ausgabebudget des
  Komprimierungsmodells gedeckelt.

Diese Schätzungen lenken Komprimierungen mitten im Zug; sie wissen nicht, wie viele Aufrufe die Aufgabe wirklich braucht.

### Komprimierungen im Hintergrund

Eine automatische Komprimierung außerhalb des Abstands zur Obergrenze blockiert den Agenten nicht. Der Prompt wird aus dem überführten Bereich gebaut, der Aufruf
für Entscheidung und Zusammenfassung läuft in einer gestarteten Task, und der Agent arbeitet weiter; die Zusammenfassung wird an einer späteren
Rundengrenze angewendet, nur auf genau den Bereich, aus dem sie berechnet wurde (Inhalts-Fingerabdruck der überführten Nachrichten — ein geänderter
Bereich verwirft sie). Es läuft immer nur eine Komprimierung.

- **Zugende**: eine fertige Komprimierung wird vor dem Speichern der Sitzung angewendet — nur Ersetzen, nie automatisches Fortsetzen. Eine noch laufende
  bleibt geparkt und wird in der nächsten Runde eingesammelt; das Zugende wartet nie auf sie. Endet ein One-Shot-Lauf
  vorher, übergibt Octomind die Komprimierung an einen Kindprozess, damit ein späteres Fortsetzen sie einsammeln kann.
- **Abstand zur Obergrenze**: auf eine offene Komprimierung wird gewartet und ihr Ergebnis ohne Veto angewendet; ohne offene läuft der Auslöser inline und
  erzwungen (siehe [Die harte Obergrenze](#die-harte-obergrenze)).
- **Fehler-Abkühlzeit**: eine gescheiterte, abgebrochene oder verworfene Komprimierung hält unerzwungene Versuche für eine Reichweite von Aufrufen zurück
  (5, 10, 20… auf der Leiter), statt in der nächsten Runde zu wiederholen. Ein langsames oder kaputtes Komprimierungsmodell bekommt also einen
  Versuch je Reichweite, nie einen je Aufruf.

### Erzwungene und automatische Komprimierung im Vergleich

Der Befehl `/done` löst die **erzwungene Komprimierung** aus, die sich anders verhält als die automatische:

| Verhalten | Erzwungen (`/done`) | Automatisch |
|----------|------------------|-----------|
| Fehler-Abkühlzeit | Umgangen | Außerhalb des Abstands zur Obergrenze angewendet |
| Amortisationsschranke | Umgangen | Außerhalb des Abstands zur Obergrenze durchgesetzt |
| Machbarkeitsprüfung („fällt nicht unter die Schwelle“) | Umgangen | Außerhalb des Abstands zur Obergrenze durchgesetzt |
| Veto der KI | Erzwungen — die KI kann nicht ablehnen | Die KI kann außerhalb des Abstands zur Obergrenze ablehnen |
| Min. Gesprächsnachrichten | 3 | Normal 5; 3, wenn von der Obergrenze erzwungen |
| Komprimierungsverhältnis | Fest das sanfteste, `2.0x` | Aus Wachstum und Reichweite berechnet, auf `2.0x`–`16.0x` geklemmt; Komprimierungen an der harten Obergrenze nutzen `16.0x` |
| Zähler aufeinanderfolgender Komprimierungen nach Erfolg | Auf 0 gesetzt | Erhöht |
| Zweck | Sitzungsgrenze — leeres Blatt | Kostenoptimierung in der Sitzung |

Beachte: `/done` ist beim Verhältnis **weniger** aggressiv als eine automatische Komprimierung unter hohem Druck: es nutzt das feste sanfteste
Verhältnis (2,0x) ohne adaptive Anpassung. Sein „leeres Blatt“ entsteht durch Umgehen der Schranken und Zurücksetzen von `consecutive_compressions` auf 0
bei Erfassung der tatsächlichen Kontextgröße, sodass die nächste Aufgabe ohne aufgelaufene Komprimierungsschuld beginnt — nicht durch ein höheres
Verhältnis.

### Bewahrung von Skills

In den Kontext eingefügte Skills werden je nach Auslöser unterschiedlich behandelt:

| Auslöser | Verhalten |
|---------|----------------------------|
| Automatisch (schwellenbasiert) | Alle aktiven Skills bleiben — ihr Inhalt bleibt im Kontext |
| `/done` (erzwungen) | Keine eingefügten Skills bleiben, auch nicht per Umgebung geladene |
| `skill(forget)` | Keine sofortige Komprimierung — der Skill wird aus der Aktivliste entfernt, und sein veralteter Inhalt fällt bei der nächsten automatischen Komprimierung natürlich weg |

**Warum `/done` anders ist:** Es markiert eine Aufgabengrenze. Die nächste Aufgabe beginnt aus einem sauberen komprimierten Zustand und aktiviert bzw.
fügt nur die Skills ein, die sie wirklich braucht.

**Warum `skill(forget)` keine Komprimierung erzwingt:** Sie wäre unnötig. Der Inhalt verschwindet bei der nächsten automatischen Komprimierung von
selbst, da er nicht mehr aktiv ist.

### Bewahrung des Kontexts

Die Wahl des Bereichs ist strukturell. Der behaltene Anker ist die letzte Nachricht des unveränderlichen Vorspanns unmittelbar vor der ersten
aufgabenstellenden Nachricht; System-, Willkommens- und `<instructions>`-Gerüst bleiben außen vor, während alte Nutzeraufgaben, frühere
Zusammenfassungen und frühere Fortsetzungs-Hüllen in die neue Zusammenfassung einfließen können.

Die automatische Komprimierung bewahrt den laufenden Austausch byteweise. Ist eine frische Nutzeranfrage die neueste, behält sie die vorige
Assistant-Antwort plus diese Anfrage und dazwischenliegende Steuernachrichten. Mitten in der Aufgabe behält sie den letzten Assistant-Schritt und
den folgenden Tool-Verkehr. `/done` ist die bewusste Ausnahme und darf die ganze Aufgabengrenze komprimieren.

Der überführte Bereich wird ersetzt durch bewahrte Nachrichten aktiver Skills, die erzeugte Zusammenfassung und — bei Bedarf — einen
Fortsetzungsumschlag mit der exakten vorigen Assistant-Antwort und Nutzeranfrage. Die Zusammenfassung behält ältere Nutzeraufgaben und den aktiven
Plan. Normale automatische Komprimierung verlangt mindestens fünf Gesprächsnachrichten im Bereich; erzwungene Komprimierungen (auch `/done` und an der
Obergrenze) drei.

### Verlustfreies Archiv und Recall

Komprimierten Text bekommst du zurück. Überführte Nachrichten werden in JSONL-Archive je Sitzung geschrieben, und (wenn die PACT-Maschinerie aus
attention und governance an ist — governance ist standardmäßig an) jede Überführung schreibt auch einen Sidecar-Index inhaltsadressierter **Block-IDs**
(`b:<hex>`). Die laufende Zusammenfassung nennt stattdessen stabile Sitzungs-Handles wie `block17`. Wiederholte Komprimierungen nutzen für denselben Block
dasselbe Handle; recall prüft weiter den zugrunde liegenden Block und akzeptiert kanonische IDs älterer Zusammenfassungen. Archiv und
sitzungslokale Namenskarte bleiben auf der Disk.

Mit dem **Tool `recall`** übergibt das Modell bis zu 2 genannte Block-IDs je Aufruf und bekommt ihren Originaltext mit Rollenlabels
(umgebender Leerraum entfernt). Der Inhalt kommt als normales Tool-Ergebnis — am Ende angehängt, ohne die Geschichte umzuschreiben — und unterliegt
dem globalen `mcp_response_tokens_threshold`. Hat die Sitzung noch keine Block-Registry oder ist eine ID unbekannt, liefert das Tool einen Fehler,
statt zu raten oder ein nicht genanntes Archiv zu durchsuchen.

Zum Beispiel ruft das Modell `recall` mit einer echten Block-ID aus der aktuellen Zusammenfassung auf:

```json
{"ids": ["block17"]}
```

Die Beispiel-ID zeigt das Format und muss ersetzt werden. Archive liegen unter `sessions/archive/<session-name>/`, mit Nachrichten in
`<compression-id>.jsonl` und Sidecars `.blocks.jsonl`. Bei aktiver attention bzw. governance brechen optionale Komprimierungen ab, wenn die
Archivprüfung scheitert; erzwungene können nach einem Speicherfehler weiterlaufen, recall fehlt dann für diesen Zyklus. Eine gescheiterte
Governance-Prüfung wird nie umgangen.

### Wissenserhalt

Jede Komprimierung kann kritisches Wissen extrahieren (Entscheidungen, Einschränkungen, Vorlieben). Neue Einträge werden angehängt, und die Liste wird
nach dem FIFO-Prinzip auf die neuesten N gekürzt (über `knowledge_retention` einstellbar, Standard 25) — bei Überschreiten fallen die ältesten weg.
Getrennt davon begrenzt `analysis_findings_max_tokens` (Standard `6000`) behaltene Ergebnisse nach Relevanz, Aktualität und Vielfalt; `0` schaltet
diesen Kanal ab.

**Lernen zwischendurch.** Octomind sagt jedem Plugin vor einer Komprimierung, dass Nachrichten wegfallen, und nach ihrer Anwendung Bescheid. Mit dem Plugin
Besydr kann jede erfolgreiche automatische Komprimierung eine Extraktion von Lehren aus den Nachrichten vor der Komprimierung starten, sodass aus den
verworfenen Zügen trotzdem gelernt wird, auch in einem einmaligen autonomen Lauf mit nur einer Nutzernachricht. Das geschieht asynchron und
blockiert die Komprimierung nie. Siehe [Lernen](13-learning.de.md).

## Quellenverweise

- [Standards](../../config-templates/default.toml)
- [Auslöser und Hintergrundkomprimierungen](../../src/session/chat/conversation_compression/mod.rs)
- [Reglermathematik](../../src/session/chat/conversation_compression/decision.rs)
- [Archiv und Kontextersatz](../../src/session/chat/conversation_compression/apply.rs)
- [Keepalive-Richtlinie](../../src/session/cache_keepalive.rs)

## Siehe auch

- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [MCP-Tools und recall](07-mcp-tools.de.md)
- [Lernen](13-learning.de.md)
- [Token-Effizienz](16-token-efficiency.de.md)
