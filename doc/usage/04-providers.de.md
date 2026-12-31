# KI-Anbieter: Modell-Routing über mehrere LLMs und lokale Modelle

Wähle und authentifiziere Modelle mit `provider:model`. Es geht um den Octomind-Hub, direkte Anbieter, lokale Endpunkte und
CLI-Modelle.

## Mit OctoHub starten

Die ausgelieferte Konfiguration nutzt standardmäßig den Octomind-Hub (`octohub:`-Modelle). Am kürzesten richtest du ihn ein, indem du `octomind` in einem Terminal startest
und auf dem ersten Bildschirm den Hub wählst, oder dich direkt anmeldest:

```bash
octomind login
octomind
```

`octomind login` startet einen Geräte-Autorisierungsablauf, zeigt einen kurzen Code und öffnet eine Bestätigungsseite im Browser. Nach der
Freigabe speichert Octomind `OCTOHUB_API_KEY` in `<data-dir>/config/.env` und die Kontositzung in `<data-dir>/config/auth.json`. Für Modelle, die du
über den Hub nutzt, brauchst du keine eigenen Zugangsdaten.

Das Standardmodell ist `octohub:auto`. Um für eine Sitzung ein anderes Modell des Hubs zu nutzen, übergib eine ausdrückliche Überschreibung:

```bash
octomind run -m 'octohub:<model>'
```

Ersetze `<model>` durch einen Modellnamen, den der Hub anbietet. Octomind sendet jeden nicht leeren Namen, und der Hub entscheidet, ob dein
Schlüssel dieses Modell nutzen darf.

Um eine andere Installation des OctoHub-Gateways zu nutzen, setze `OCTOHUB_API_URL` auf ihre Basis-URL und `OCTOHUB_API_KEY` auf den von ihr ausgestellten Schlüssel. Hört dein Gateway zum Beispiel lokal auf Port 8080:

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### Routing nach Zweck mit `octohub:auto`

Octomind nennt im Header `X-Model-Purpose`, wofür jede Anfrage dient, damit ein Gateway für `octohub:auto` ein Modell nach Zweck
wählen kann. Es sendet einen von zwei Werten:

| Zweck | Octomind-Profil |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

Die ausgelieferte Konfiguration nutzt `octohub:auto` für beide. Dies sind Änderungen an bestehenden Profilen, keine vollständige Ersatzkonfiguration;
behalte die anderen Felder:

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

Der Header reserviert auch den Wert `supervisor`, den Octomind nicht mehr sendet: diese Arbeit erledigt jetzt das Plugin Besydr,
mit eigenen Anfragen und Einstellungen. Das Gateway steuert Routing und Modellverfügbarkeit; Octomind implementiert keine
Routing-Richtlinie.

## Eigene Schlüssel mitbringen

Du kannst den Hub auslassen. Am kürzesten geht es mit der interaktiven Einrichtung:

```bash
octomind configure
```

Wähle deinen Anbieter, gib den Schlüssel auf Nachfrage ein (verdeckte Eingabe) und wähle das Hauptmodell. Die Einrichtung fragt dann, ob die
Komprimierung dasselbe Modell nutzen soll; antworte `n`, um ein günstigeres zu wählen. Der Schlüssel wird im nutzerweiten
`<data-dir>/config/.env` gespeichert (unter Unix nur für den Besitzer lesbar), nie in `config.toml`. Derselbe Bildschirm erscheint beim ersten
interaktiven Start von `octomind`, wenn noch keine Konfiguration existiert.

Besydr, das Programm, das die Arbeit des Agenten prüft, nutzt zwei eigene Modelle, standardmäßig `octohub:auto`, die den Hub brauchen. Ist Besydr installiert, fragt die Einrichtung deshalb nach der Wahl deines Anbieters `Set up Besydr's models now? [y/N]`; `y` öffnet `besydr configure`.

Zum Einrichten von Hand exportiere deine Zugangsdaten. Zum Beispiel für OpenAI:

```bash
export OPENAI_API_KEY="your_key"
```

Ersetze `your_key` durch deinen Schlüssel. Ändere in der erzeugten Konfiguration `name` in beiden vorhandenen Profilen und behalte die übrigen
Einstellungen. Eine Überschreibung nur des Hauptmodells lässt das ausgelieferte Komprimierungsprofil auf dem Octomind-Hub:

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

Prüfe dann und starte eine Sitzung:

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

Nutze ein Modell, auf das dein Anbieterkonto zugreifen kann. Ein ausdrückliches Rollenmodell kann den Standard für das Hauptmodell überschreiben; sieh unter
[Rollen](06-roles.de.md) nach, falls ein anderes Modell auftaucht.

### Vorrang der Umgebungsdatei

Anbieter-Clients lesen Zugangsdaten aus der Umgebung. `octomind config --api-key` weigert sich, einen Schlüssel zu speichern; lege Zugangsdaten in die
Umgebung oder eine `.env`-Datei, oder lass `octomind configure` das Nutzer-`.env` für dich schreiben.

Octomind lädt Zugangsdaten aus drei Quellen, spätere überschreiben frühere:

1. Prozessumgebung
2. Nutzerweit `<data-dir>/config/.env`
3. Projektlokal `./.env`

Ein Projekt-`.env` kann andere Zugangsdaten als die Nutzerdatei wählen. Lege zum Beispiel diese Zeile mit deinem echten Schlüssel in `.env` und halte
die Datei aus der Versionsverwaltung heraus:

```bash
OPENAI_API_KEY="your_key"
```

Entferne veraltete Zuweisungen aus späteren Dateien, wenn ein exportierter Wert wirken soll. Der Umgang mit leeren Werten variiert je Anbieter; nutze
keine leere Zuweisung als Fallback. `OCTOMIND_CONFIG_PATH` ändert das Verzeichnis der Nutzer-Zugangsdaten nicht.

## URLs lokaler Endpunkte

Wähle in `octomind configure` `local` für jeden Modellserver auf diesem Rechner. Die Zeile `ollama` ist Ollama Cloud.

`local:` nutzt standardmäßig `http://localhost:11434/v1/chat/completions`. `ollama:` nutzt standardmäßig `https://ollama.com/v1/chat/completions`, setze also
für einen lokalen Ollama-Server einen ausdrücklichen Endpunkt:

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

Dazu muss das Modell auf deinem laufenden Server verfügbar sein. Konfiguriere auch die Komprimierung, wenn alle Modellanfragen lokal bleiben sollen;
ein Plugin wie Besydr hat eigene Modelleinstellungen. Nutze bei `LOCAL_API_URL` und `OLLAMA_API_URL` den vollen Endpunktpfad;
`OCTOHUB_API_URL` nimmt eine Basis-URL. Der Adapter `openai:` nutzt die Responses API; nutze `local:` für einen lokalen, zu Chat Completions
kompatiblen Endpunkt.

## Lokale CLI-gestützte Modelle

Der besondere Meta-Anbieter `cli` führt eine lokale Agenten-CLI aus und überspringt die Prüfung der Zugangsdaten. Sein Format ist `cli:<backend>/<model>`:

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

Wähle ein Modell, das dein installiertes Backend akzeptiert, und ändere die vorhandene Tabelle `[model]`. Das Backend muss getrennt installiert und
angemeldet sein. Bekannte Adapter sind `codex`, `claude`, `cursor` und `gemini`; andere Backend-Namen nutzen den allgemeinen Adapter. Das Programm
heißt standardmäßig wie das Backend, außer bei Cursor: `cursor-agent`.

| Variablenmuster | Wirkung |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | Programmname oder Pfad; der Backend-Name steht in Großbuchstaben |
| `CLI_<BACKEND>_EXTRA_ARGS` | Zusätzliche Argumente, an Leerraum getrennt, ohne Shell-Quoting |
| `CLI_<BACKEND>_MODEL_FLAG` | Das Modell-Flag des Adapters überschreiben |
| `CLI_<BACKEND>_PROMPT_FLAG` | Das Prompt-Flag des Adapters überschreiben |

Das Codex-Backend akzeptiert auch diese Kompatibilitätsvariablen:

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` und `CLI_CODEX_REASONING_EFFORT` haben Vorrang vor ihren `CODEX_`-Aliasen. Die Komprimierung braucht weiterhin
einen eigenen funktionierenden Anbieter.

## Modelle wechseln

Nur den aktuellen Aufruf überschreiben:

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

Die aktive Sitzung ändern:

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

Oder ändere `[model].name` für den dauerhaften Standard. Rollen- und Komprimierungsprofile können das Hauptprofil überschreiben, wie unter
[Konfiguration](03-configuration.de.md#modellprofile-und-zwecke) beschrieben.

## Anbieter-Einrichtung diagnostizieren

Sieh dir die geladenen Einstellungen an und stelle eine kleine Anbieteranfrage:

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` meldet die Octomind-Anmeldung getrennt von einem manuell exportierten Gateway-Schlüssel. Seine Zeilen zu den Zugangsdaten sind unvollständig und
enthalten alte Google-/AWS-Variablennamen; die tatsächlichen Eingaben stehen in der Anbieterreferenz unten. Die Konfigurationsprüfung prüft
Konfiguration und Modellnamen, nicht die entfernte Authentifizierung oder den Kontozugriff.

Häufige Fehler:

- `Invalid model format`: gib beide Teile von `provider:model` an.
- `Unsupported provider`: nutze ein Präfix aus der Anbieterreferenz unten.
- Fehlende Zugangsdaten: setze die Variablen des gewählten Präfixes oder führe `octomind login` für den Standard-Hub von Octomind aus.
- Der Octomind-Hub lehnt deinen Schlüssel ab: erzwinge eine neue Anmeldung, um den auf dem Rechner gespeicherten Schlüssel zu ersetzen:

```bash
octomind login --force
```

## Anbieterreferenz

Die Tabelle entspricht `octolib` 0.62.3, festgeschrieben in `Cargo.lock`. Endpunktvariablen sind optionale Überschreibungen.

| Anbieter | Präfix | Variablen für Zugangsdaten und Routing | Endpunkt-Überschreibung |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | Anmeldung mit `octomind login chatgpt`; nutzt deinen ChatGPT-Tarif | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` oder `GOOGLE_APPLICATION_CREDENTIALS`; optional `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`; optional `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` und `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` oder `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`; optional `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`, ohne ihn `MODEL_API_KEY` | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | `OCTOHUB_API_KEY`, falls nötig | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` ist optional | `OLLAMA_API_URL` |
| Lokaler OpenAI-kompatibler Endpunkt | `local` | `LOCAL_API_KEY` ist optional | `LOCAL_API_URL` |

Das historische Präfix `google:` nimmt die heutige Anbieter-Factory nicht an; nutze `google-vertex:` oder `google-studio:`. Das Präfix `kimi:` ist
ein Alias von `moonshot:` und nutzt `MOONSHOT_API_KEY`.

Folge für ein anderes Präfix demselben Vorgehen mit Export und Profil wie oben, mit der passenden Variable und dem Modell. Die Zuordnung bei
OpenRouter ist nur bei fehlenden Variablen `Octomind` und `https://octomind.run`:

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## Siehe auch

- [Konfiguration](03-configuration.de.md) — Modellprofile und Rangfolge
- [Umgebungsvariablen](../reference/04-environment-variables.de.md) — breitere Referenz der Laufzeitvariablen
- [Komprimierung](08-compression.de.md) — Verhalten des Komprimierungsprofils
