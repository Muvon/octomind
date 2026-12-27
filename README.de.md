<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind — Open-Source-Harness für Coding-Agenten" />
  </a>

  <h3>Ein Open-Source-Coding-Agent für dein Terminal. Nutze ihn mit dem Modell deiner Wahl.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Website](https://octomind.run) · [Doku](https://octomind.run/docs/) · [Tap-Registry](https://github.com/muvon/octomind-tap) · [Benchmarks](#benchmarks) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind liest und bearbeitet deinen Code, führt Befehle aus und durchsucht dein Repository. Es arbeitet mit OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama und anderen Anbietern. Es fragt dich nicht bei jedem Tool-Aufruf um Erlaubnis: In einer Datei legst du [Regeln](#guardrails-richtlinien-als-code) dafür fest, was es nicht tun darf, sodass derselbe Agent in der CI laufen kann, ohne dass jemand zusieht. Standardmäßig gibt es keine solche Datei, und er kann jedes Tool nutzen, das seine Rolle erlaubt.

Installiere es unter macOS (Apple Silicon) oder Linux und starte es dann in deinem Projekt. Beim ersten Start fragt es, welchen Modellanbieter es nutzen soll. [Windows, Homebrew und weitere Optionen](#installation).

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

Auf demselben Modell wie Codex CLI verbrauchte Octomind je gelöster Aufgabe etwa ein Drittel weniger Tokens auf gpt-6.1-sol und halb so viele auf gpt-6.2-astra. Gegen [Freehand](https://github.com/microsoft/FreeHand), Microsofts Agenten mit nur einem Tool, löste es auf gpt-6.3-astra ebenso viele Einzelaufgaben mit etwa gleich vielen Tokens je Lösung:

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind gegen Codex CLI, Freehand und Pi auf demselben Modell, octobench-GOLD-Suite, 5 Runden je Client. gpt-6.1-sol: In den Einzelläufen lösten beide 38 von 65, Tokens je Lösung 3,4M bei Codex CLI und 2,2M bei Octomind, Kosten je Lösung $0,59 und $0,45. gpt-6.2-astra: Codex CLI löste 56 von 65 und Octomind 53 von 65, Tokens je Lösung 3,0M und 1,5M, Kosten je Lösung $1,85 und $1,15. gpt-6.3-astra: Freehand und Octomind lösten je 54 von 65, Tokens je Lösung bei beiden 1,7M, Kosten je Lösung $1,45 bei Freehand und $1,37 bei Octomind. Getrenntes Paar auf gpt-6.3-astra: Pi löste 56 von 65 und Codex CLI 53 von 65, Tokens je Lösung 3,1M und 2,9M, Kosten je Lösung $1,88 und $1,81">
    </picture>
  </a>
</p>

Die Lösungsraten in den Einzelläufen waren auf gpt-6.1-sol und, gegenüber Freehand, auf gpt-6.3-astra gleich und zeigten auf gpt-6.2-astra keinen klaren Unterschied (56 von 65 für Codex CLI, 53 von 65 für Octomind). Pi und Codex CLI liefen auf gpt-6.3-astra als getrenntes Paar und lösten 56 und 53 von 65. [Zahlen und Aufzeichnungen je Runde](#octomind-vs-codex-cli-freehand-und-pi-auf-demselben-modell).

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind behebt den Fehler mit verschachtelten Bereichen, besteht alle sieben Tests und lässt die Testdatei unverändert">
  </a>
</p>

Die [aufgezeichnete Demo einer Fehlerbehebung](examples/fix-a-bug): zwei fehlschlagende Tests, eine Korrektur durch den Agenten und ein unabhängiger erneuter Testlauf.

Octomind ist Open Source unter Apache 2.0. Die Standardinstallation lädt außerdem [Besydr](#besydr) herunter, ein kostenloses Closed-Source-Plugin, das die Arbeit plant, prüft und daraus lernt. Eine Zeile in der Konfiguration schaltet es ab.

## So funktioniert es

Das Diagramm folgt einem Turn, von deiner Nachricht bis zur Antwort: was das Modell zu sehen bekommt, wie es Tools ausführt, wann der Turn enden darf und woran sich die nächste Sitzung erinnert. Octomind, links, führt die Schleife aus. [Besydr](https://besydr.com), rechts, wird an fünf Stellen gefragt.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Zwei Spuren. Octomind (Open Source) führt die Agentenschleife aus: Prompt, Zusammenstellung des Kontexts (AGENTS.md und Skills, Komprimierung), Modell, Tool-Schleife (Guards, MCP-Tools, Hooks, Wiederholungsstopp), Ende des Turns, Validatoren, Antwort. Besydr (Closed Source, kostenlos mit Octomind, besydr.com) beantwortet fünf Ereignisse dieser Schleife: bei jedem Prompt ergänzt es passende Lektionen und feste Regeln, vor Tool-Aufrufen kann es einen Aufruf ablehnen, nach Tool-Aufrufen kürzt es große Ergebnisse und fügt Hinweise zur Schleife hinzu, wenn das Modell fertig meldet, führt es die Abschlussprüfung aus, und bei /done oder beim Beenden lernt es Lektionen, die spätere Sitzungen abrufen">
</picture>

- **Was das Modell sieht**, wird einmal je Benutzernachricht zusammengestellt, nicht je Tool-Runde: `AGENTS.md`, die Skills, deren Regeln zum Prompt passen (Standardordner mit `SKILL.md`), und die Tool-Pakete, die diese Skills brauchen (sie starten bei Bedarf ihre eigenen MCP-Server). Besydr ergänzt die wenigen passenden früheren Lektionen und deine festen Regeln. [Skills](doc/usage/15-skills.de.md) · [Lernen](doc/usage/13-learning.de.md)
- **Komprimierung** ersetzt ältere Turns durch eine Zusammenfassung, wenn das Gespräch lang wird. Die Originalnachrichten bleiben im Archiv der Sitzung, und die Zusammenfassung sagt, aus welchem Block davon jeder Teil stammt. Der Agent kann jeden Block mit dem Tool `recall` Wort für Wort zurückholen. Er kommt als normales Tool-Ergebnis an, die Nachrichten davor ändern sich also nicht und der Prompt-Cache bleibt gültig. [Komprimierung](doc/usage/08-compression.de.md)
- **Guards, Hooks und Validatoren** sind Regeln in `.agents/guardrails.toml` und die Skripte, die sie aufrufen. Kein Modell entscheidet, ob sie gelten, und sie laufen vor den Prüfungen von Besydr. [Guardrails](doc/usage/18-guardrails.de.md)
- **Wiederholte Tool-Runden** beenden den Turn mit einem Hinweis, sobald `max_identical_rounds` (Standard 10) identische Runden in Folge gelaufen sind. Das macht Octomind selbst, mit oder ohne Besydr.

### Besydr

[Besydr](https://besydr.com) plant die Arbeit, prüft sie und lernt daraus. Es ist ein separates Closed-Source-Programm und bisher kostenlos mit Octomind. Octomind selbst ist Open Source (Apache 2.0) und führt die Agentenschleife, die Tools und die Guardrails aus.

Octomind führt Besydr als Plugin aus. An festen Stellen der Schleife schickt Octomind ihm ein Ereignis, wartet auf die Antwort und wendet sie an:

| Wann | Was Besydr tut |
|---|---|
| Bei jedem Prompt | Ergänzt die wenigen passenden früheren Lektionen und deine festen Regeln zu dem, was das Modell sieht |
| Vor Tool-Aufrufen | Prüft die Runde von Aufrufen und lehnt einen nur ab, wenn es einen Konflikt bestätigt |
| Nach Tool-Aufrufen | Kürzt ein zu großes Ergebnis auf die Zeilen, die die Aufgabe braucht, und fügt einen Hinweis hinzu, wenn Runden sich wiederholen oder nichts Neues bringen |
| Das Modell meldet fertig | Prüft die Arbeit gegen eine Checkliste, die aus deiner Bitte erstellt wurde; Lücken schicken den Agenten zurück an die Arbeit |
| `/done` oder Sitzungsende | Zieht Lektionen aus der Sitzung in deinen eigenen Worten; spätere Sitzungen rufen die passenden ab |

Besydr erstellt und führt auch den Plan fort, den `/plan` anzeigt. Eine neue Konfiguration führt Besydr auf, und Octomind lädt es bei der ersten Nutzung herunter; ein Besydr-Server bedient dann alle deine Sitzungen. Setze `enabled = false` in seinem Eintrag, um eine einfache Agentenschleife ohne es zu betreiben. [Wie Octomind Besydr ausführt](doc/usage/14-supervisor.de.md) · [Plugin-Protokoll](doc/integration/05-plugins.de.md) · [Lernen](doc/usage/13-learning.de.md) · [Besydr-Doku](https://besydr.com/docs)

## Warum Octomind?

Octomind ist für lange Aufgaben und für Läufe gebaut, bei denen niemand zuschaut:

- **Regeln in einer Datei statt Freigabe-Nachfragen.** [Guardrails](doc/usage/18-guardrails.de.md) sind TOML-Regeln und Skripte: Guards laufen vor einem Tool-Aufruf, Hooks nach seinem Ergebnis, Validatoren nach einem Turn. Niemand muss etwas anklicken, deshalb funktionieren sie auch in CI, Daemons und geplanten Läufen.
- **Veröffentlichte Benchmarks.** Die Aufgaben, die Aufzeichnungen je Runde und eine Anleitung zum Nachstellen sind bei den [Benchmarks](#benchmarks) verlinkt.
- **Fertige Agenten.** `octomind run developer` lädt einen paketierten Agenten (Prompt, Modell, MCP-Server, Tool-Berechtigungen) aus einem [Tap](doc/integration/04-tap-system.de.md). Ein Agent ist eine Datei, `agents/<name>/default.toml`, und seine Spezialgebiete sind Skills, die geladen werden, wenn deine Bitte zu ihnen passt; ein privater Tap kann Varianten wie `acme:reviewer` hinzufügen. Veröffentliche deinen eigenen mit einem Repo.
- **Lange Sitzungen.** Die [Komprimierung](doc/usage/08-compression.de.md) kürzt den älteren Teil eines langen Gesprächs und behält die Aufgabe und deine letzten Nachrichten.
- **Lernt das Projekt während deiner Arbeit.** Durch [Besydr](https://besydr.com) werden Korrekturen und Regeln, die du nennst, zu Lektionen, zitiert aus deinen eigenen Worten und auf Projekt und Rolle beschränkt, und kommen in späteren Sitzungen wieder. [Lernen](doc/usage/13-learning.de.md)
- **Jedes Modell, jedes Budget.** Nutze den Octomind-Hub oder deinen eigenen Schlüssel (OpenRouter, Anthropic, OpenAI, DeepSeek, Ollama und mehr), wähle ein Modell je Rolle und begrenze die Ausgaben je Anfrage und je Sitzung. Am Sitzungslimit fragt eine Terminal-Sitzung y/N; am Anfragelimit stoppt sie die Anfrage. Ein nicht interaktiver Lauf stoppt bei beiden Limits mit Exit-Code 75.
- **Schlichte TOML-Konfiguration.** Modelle, Tools, Rollen, Guardrails und Budgets legst du in TOML-Dateien fest, ohne Code zu schreiben.

```bash
# Interaktiv
octomind run developer

# Nicht interaktiv — CI, Skripte, Automatisierung
echo "Explain the auth module" | octomind run developer --format plain

# Daemon — läuft weiter, du sprichst ihn aus einem anderen Terminal an
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## Schnellstart

**1. Installieren** (macOS, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Unter Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

Unter macOS kannst du auch mit Homebrew installieren:

```bash
brew install muvon/tap/octomind
```

**2. Wähle, woher die Modelle kommen.** Starte octomind einmal in einem Terminal:

```bash
octomind
```

Bevor er eine Konfiguration schreibt, fragt der erste interaktive Lauf, woher die Modelle kommen sollen:

- **Octomind-Hub** (empfohlen): eine Anmeldung im Browser, `auto` wählt ein Modell für jede Aufgabe, bezahlt mit Guthaben, das du kaufst.
- **Dein eigener Anbieter**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud und jeder andere Anbieter, den octomind unterstützt. Octomind fragt den Schlüssel mit verdeckter Eingabe ab, speichert ihn in seiner eigenen `.env` (nur für dich lesbar) und listet die Modelle des Anbieters zur Auswahl. Ein Modell kann sowohl den Hauptagenten als auch die Komprimierung bedienen, oder du wählst beide getrennt.
- **Auf diesem Computer**: Wähle `local` für jeden Modellserver, den du selbst betreibst. Er braucht keinen Schlüssel und listet die Modelle dieses Servers. Die Standardadresse ist `localhost:11434`, die auch Ollama nutzt; setze `LOCAL_API_URL` für einen anderen Server. Besydr hat eigene Modelleinstellungen.
- **Überspringen**: die ausgelieferten Standardwerte behalten (`octohub:auto`).

Mit `octomind configure` änderst du das später. Skripte, per Pipe übergebene Eingaben und Läufe mit `--format` sehen diesen Bildschirm nie; sie nutzen die Standardkonfiguration.

**3. Starte einen Agenten** in deinem Projekt:

```bash
cd ~/your/project
octomind run developer
```

Du bist jetzt in einer Sitzung mit dem Agenten `developer`. Er liest deinen Code und führt Befehle selbst aus. Die Oberfläche ist eine schlichte Eingabezeile mit Markdown-Darstellung — keine TUI zu erlernen, sie funktioniert also über SSH, in `tmux` und in CI-Logs. Beim ersten Start eines Agenten installiert er womöglich seine Tools und fragt nach Zugangsdaten.

> `developer` kommt aus dem Standard-Tap [`muvon/tap`](https://github.com/muvon/octomind-tap), nicht aus deiner lokalen Konfiguration. Ein einfaches `octomind run` startet `default` aus der Konfiguration, `assistant`, den globalen Assistenten. Eine Rolle in deiner Konfiguration mit demselben Namen wie ein Tap-Agent hat Vorrang vor dem Tap-Agenten.

## Benchmarks

Gemessen mit [octobench](https://github.com/Muvon/octobench), einem Benchmark aus gemergten Pull Requests von Open-Source-Projekten. Jeder Agent arbeitet im Repo vor der Korrektur; zurückgehaltene Tests aus der gemergten Korrektur entscheiden über Bestehen oder Scheitern. Das sind veröffentlichte Ergebnisse, keine Messung dieses Checkouts.

### Octomind vs. Codex CLI, Freehand und Pi auf demselben Modell

Die GOLD-Suite von octobench besteht aus 13 Einzelaufgaben und zwei Sequenzen mit 15 Turns, die über das Kontextfenster des Modells hinauswachsen. Für jedes Modell ließen Octomind und ein anderer Client die Suite fünfmal mit demselben Reasoning-Effort und Kontextfenster laufen, zwischen dem 8. November und dem 23. Dezember 2026. Danach durchliefen Pi und Codex CLI die Suite auf gpt-6.3-astra als zweites Paar, ebenfalls fünfmal, zwischen dem 23. und 27. Dezember. Als Lösung zählt eine bestandene Einzelaufgabe oder ein bestandener Sequenz-Turn.

| Modell | Client | Gelöste Einzelläufe | Bestandene Sequenz-Turns | Tokens je Lösung | Kosten je Lösung |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3,4M | $0,59 |
| | Octomind | 38/65 | 140/140 | 2,2M | $0,45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3,0M | $1,85 |
| | Octomind | 53/65 | 134/140 | 1,5M | $1,15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1,7M | $1,45 |
| | Octomind | 54/65 | 137/140 | 1,7M | $1,37 |
| gpt-6.3-astra, zweites Paar | Pi | 56/65 | 140/140 | 3,1M | $1,88 |
| | Codex CLI | 53/65 | 140/140 | 2,9M | $1,81 |

- **Gleich viele Lösungen, weniger Tokens als Codex CLI.** Auf gpt-6.1-sol lösten beide Clients 38 von 65 Einzelläufen und alle 140 gewerteten Sequenz-Turns. Eine Runde verbrauchte mit Octomind 76,6M Tokens und mit Codex CLI 122,4M.
- **Der Abstand bei den Lösungen auf gpt-6.2-astra ist kein klarer Unterschied.** Codex CLI löste 56 Einzelläufe und Octomind 53; der gepaarte Test von octobench ergibt p=0,45. Eine Runde verbrauchte mit Octomind 54,5M Tokens und mit Codex CLI 114,8M.
- **Nah an Freehand auf gpt-6.3-astra.** Beide lösten 54 von 65 Einzelläufen. Eine Runde kostete $52,47 mit Octomind und $56,05 mit Freehand: Die Tokensummen lagen nah beieinander, aber Freehand zahlte für mehr davon den vollen Eingabepreis und schrieb mehr Ausgabe ([warum die Kosten abweichen](https://octomind.run/blog/octomind-vs-freehand)). Octomind verfehlte drei Sequenz-Turns und Freehand keinen; alle drei Fehlschläge betrafen Checks, die der ursprüngliche Prompt nicht erwähnte ([Protokolländerung](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)).
- **Octomind verbrauchte bei der längsten Sequenz weniger Tokens, Freehand bei den meisten anderen Aufgaben.** Die DuckDB-Sequenz brauchte im Median 16,3M Tokens mit Octomind und 29,9M mit Freehand. Freehand verbrauchte weniger Tokens bei der ESLint-Sequenz (2,4M gegenüber 5,6M) und bei 12 der 13 Einzelaufgaben. Aufgabe für Aufgabe, bei der Arbeit, die beide lösten, war Freehand auch günstiger (relativer Kostenindex 0,82 gegenüber 1,09), und seine Runden brauchten weniger Agentenzeit (2,8 Stunden gegenüber 3,6).
- **Pi und Codex CLI liefen auf gpt-6.3-astra als getrenntes Paar.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) löste 56 von 65 Einzelläufen und Codex CLI 53, das ist kein klarer Unterschied; beide bestanden alle 140 gewerteten Sequenz-Turns. Eine Runde verbrauchte 120,9M Tokens mit Pi und 110,8M mit Codex CLI, fast alle davon aus dem Cache gelesen, und brauchte 4,3 und 3,1 Stunden Agentenzeit. Eine Runde im ersten Paar verbrauchte 63,2M Tokens mit Octomind und 64,8M mit Freehand. Die Paare liefen an verschiedenen Tagen, und ein ESLint-Prompt war anders formuliert ([Protokolländerung](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)). Zahlen aus verschiedenen Paaren zeigen deshalb die Größenordnung und sind kein kontrollierter Vergleich.
- **Jede Runde ist veröffentlicht.** Ergebnisübersichten: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra). Aufzeichnungen je Runde: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md). Wie die Suite ausgewählt wurde: [GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md).

### Vier Agenten auf 25 Aufgaben

Der Lauf vom 30. Juli 2026: **25 Aufgaben aus gemergten Pull Requests** in Python, PHP, Rust, C++ und JavaScript, vier Agenten. Claude Code, Codex und opencode liefen ohne Tuning. Octomind lief mit für glm-5.2 angepassten Einstellungen und in einem Build mit einer zusätzlichen Prüfung, die den Agenten zurückschickt, wenn er zu früh aufhört.

| | gelöst | Judge Σ / 2500 | Kosten | Laufzeit |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63,43 | 3,6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81,79 | 6,7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14,86 | 1,0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129,54 | 3,3h |

- **Das Harness zählt.** opencode nutzte dasselbe Modell und denselben Endpunkt; octomind löste 24 gegenüber 19 zu etwa halben Kosten. Verglichen werden ganze Harnesses, einschließlich der angepassten Einstellungen von octomind, nicht einzelne Funktionen.
- **Kein Prompt-Caching für glm-5.2.** Es zahlte den vollen Input-Preis, während Opus etwa 97% der erneut gelesenen Kontexte zu Cache-Preisen abrechnete. octomind lag trotzdem bei Lösungen, Kosten und Laufzeit vor claude code. codex war billiger und schneller und löste weniger Aufgaben.
- **Nachstellbar.** Tabelle je Fall, Artefakte und Anleitung zum Nachstellen: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Hintergrund: [Blogbeitrag](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Guardrails: Richtlinien als Code

Lege eine `.agents/guardrails.toml` in dein Repo, und Octomind wendet ihre Regeln auf jede Sitzung an, die du dort startest. Du musst keinen Code kompilieren und kein Plugin installieren.

```toml
# Ablehnung vor dem Aufruf — eine Klasse von Aufrufen blockieren, bevor sie ausgeführt werden
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Bedingte Regel — greift erst, nachdem der Agent in dieser Sitzung git status ausgeführt hat
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| Ebene | Wann sie läuft | Was sie tut |
|---|---|---|
| **Guards** | Vor einem Tool-Aufruf | Blockiert einen Aufruf nach seiner Fähigkeit (der Art des Tools, etwa `shell`), seinen Argumenten (Regex) und dem, was in der Sitzung schon lief. Der Agent bekommt deine Meldung statt eines Ergebnisses. |
| **Hooks** | Nach einem Tool-Ergebnis | Führt dein Skript aus. Endet es mit einem Status ungleich null, bekommt der Agent sein stdout als Nachricht und kann einen Lint- oder Formatfehler im selben Turn beheben. |
| **Validatoren** | Nach einem Turn | Führt dein Skript aus, wenn der Agent fertig ist. Endet es mit einem Status ungleich null, bekommt der Agent sein stdout und startet einen weiteren Turn, niemand muss die Änderung also von Hand freigeben. |

Wenn du Claude-Code-Hooks kennst: Guards sind in TOML deklarierte `PreToolUse`-Ablehnungen, Hooks sind `PostToolUse`, Validatoren sind `Stop` — für die üblichen Fälle sind keine Skripte nötig.

Beispiele für Hook- und Validator-Skripte: [Guardrails-Leitfaden](doc/usage/18-guardrails.de.md).

## Ein Harness, fünf Oberflächen

Deine Rollen, Tools und Guardrails funktionieren in allen fünf gleich.

| Oberfläche | Wofür | Doku |
|---|---|---|
| Interaktive CLI | Tägliche Arbeit, jedes Fachgebiet | [Sitzungen](doc/usage/05-sessions.de.md) |
| Nicht interaktiv (`--format plain` / `jsonl`) | CI, Skripte, geplante Jobs | [CLI-Referenz](doc/reference/01-cli-reference.de.md) |
| Daemon + `send` | Hintergrundagenten, laufende Überwachung | [Daemon & Hooks](doc/integration/03-daemon-and-hooks.de.md) |
| WebSocket (`octomind server`) | IDE-Plugins, Dashboards, Integrationen | [WebSocket-Server](doc/integration/01-websocket-server.de.md) |
| ACP (`octomind acp`) | Agent in Zed, JetBrains, VS Code, Neovim oder einem anderen ACP-Editor | [ACP-Protokoll](doc/integration/02-acp-protocol.de.md) |

Brauchst du maschinenlesbare Ergebnisse? Übergib `--schema schema.json`, um die finale Antwort auf ein JSON Schema zu beschränken (erfordert ein Modell mit Unterstützung für strukturierte Ausgaben). Siehe [Strukturierte Ausgabe](doc/usage/11-structured-output.de.md).

## Funktionen

| Funktion | Was du bekommst | Mehr erfahren |
|---|---|---|
| **Agenten & Taps** | Paketierte Agenten mit Modell, Prompt, MCP-Servern und Berechtigungen; installiert ihre Tool-Abhängigkeiten bei der ersten Nutzung | [Tap-System](doc/integration/04-tap-system.de.md) |
| **Rollen** | Modell, Systemprompt und Tools je Rolle | [Rollen](doc/usage/06-roles.de.md) |
| **Workflows** | Mehrstufige Pipelines, jeder Schritt mit eigenem Modell und Toolset | [Workflows](doc/usage/09-workflows.de.md) |
| **MCP-Client** | stdio- und Streamable-HTTP-Server, mit OAuth; Server mitten in der Sitzung aktivieren und deaktivieren | [MCP-Tools](doc/usage/07-mcp-tools.de.md) |
| **Agent Skills** | Standard-Skills mit `SKILL.md` aus dem Tap-Namensraum der Sitzung, aus `.agents/skills/` im Projekt und aus `~/.agents/skills/`, in dieser Reihenfolge. Sie werden bei Bedarf aktiviert, so bleibt dein Kontext klein | [Skills](doc/usage/15-skills.de.md) |
| **Lokale Projekt-Tools** | Ausführbare Skripte in `.agents/tools/` werden automatisch als Tools registriert | [Lokale Tools](doc/usage/17-local-tools.de.md) |
| **Plugins & `AGENTS.md`** | Agent Plugins (`plugin.json` + Skills + `mcp.json`) aus Taps, `.agents/plugins/` oder `~/.config/agents/plugins/`; die `AGENTS.md` des Projekts wird beim Sitzungsstart geladen | [Konfiguration](doc/usage/03-configuration.de.md) |
| **Besydr** | Plant die Arbeit, prüft, ob sie erledigt ist, kürzt lange Tool-Ausgaben und speichert Lektionen je Projekt und Rolle. Es ist ein separates Closed-Source-Programm, bisher kostenlos mit Octomind, das Octomind als Plugin ausführt; `enabled = false` schaltet es ab | [besydr.com](https://besydr.com), [Wie Octomind es ausführt](doc/usage/14-supervisor.de.md), [Lernen](doc/usage/13-learning.de.md) |
| **Sandbox** | `--sandbox` blockiert Schreibzugriffe außerhalb des Arbeitsverzeichnisses, außer in wenige Pfade wie `~/.local/share` und Temp-Ordner. Sie nutzt Landlock (Linux) oder Seatbelt (macOS), und jede Shell, jeder MCP-Server und jeder Sub-Agent erbt sie | [Konfigurationsreferenz](doc/reference/03-config-reference.de.md) |
| **Token-Effizienz** | Kosten, gerechnet mit Prompt-Cache-Preisen, und Komprimierung, die läuft, wenn sie mehr sparen sollte, als sie kostet | [Token-Effizienz](doc/usage/16-token-efficiency.de.md) |

### Agenten

```bash
octomind run developer            # Entwicklungsarbeit
octomind run doctor               # Gesundheitsfragen
octomind run lawyer               # Rechtsfragen; Verfahren je Rechtsordnung sind Skills
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # einen Fach-Skill vorab laden
octomind run developer --readonly # nur als schreibgeschützt markierte Tools können laufen
```

Wenn du einen Agenten startest, holt Octomind sein Manifest aus der Tap-Registry, installiert benötigte Binaries, löst Zugangsdaten auf, startet die passenden MCP-Server und öffnet dann die Sitzung.

Baue und registriere deinen eigenen:

```bash
octomind tap init yourteam/my-tap   # Grundgerüst anlegen, validieren, git-init, lokal registrieren
octomind tap yourteam/my-tap        # auf einem anderen Rechner, nach der Veröffentlichung auf GitHub
```

Das Präfix `octomind-` wird automatisch ergänzt: `yourteam/my-tap` entspricht dem Repository
`yourteam/octomind-my-tap`.

## Installation

| Methode | Befehl |
|---|---|
| **Installationsskript** (empfohlen) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Installationsskript** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket`, dann `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **Aus dem Quellcode** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

Das Installationsskript erkennt Betriebssystem und Architektur (Linux auf x86_64/aarch64, macOS auf Apple Silicon) und installiert nach `~/.local/bin/`. Mit `--install-dir <DIR>` oder `OCTOMIND_INSTALL_DIR` änderst du das Ziel. Unter Windows (x86_64/aarch64) installiert `install.ps1` nach `%LOCALAPPDATA%\octomind\bin` und fügt das Verzeichnis deinem Benutzer-`PATH` hinzu; auch es beachtet `OCTOMIND_INSTALL_DIR` und `OCTOMIND_VERSION`. `install.sh` funktioniert weiterhin aus Git Bash oder MSYS2.

**Befehl nicht gefunden?** Füge das Installationsverzeichnis deinem `PATH` hinzu:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Für den Bau aus dem Quellcode braucht es `protoc`; die Voraussetzungen je Betriebssystem stehen unter [Aus dem Quellcode bauen](doc/dev/01-building-from-source.de.md).

Prüfen:

```bash
octomind --version
octomind config      # die Standardkonfiguration erzeugen
octomind run         # die erste Sitzung starten
```

Shell-Vervollständigung: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Modellzugang

Mit `octomind configure` wechselst du jederzeit zwischen dem Hub und deinem eigenen Anbieter. Es ändert nur die beiden Modellnamen (Hauptmodell, Komprimierung) und behält den Rest deiner Konfiguration samt Kommentaren.

**Octomind-Hub** — wähle den Hub in `octomind configure` oder führe `octomind login` aus (du bestätigst einen Code im Browser, wie bei `gh auth login`). So oder so wird der Hub-Schlüssel auf deinem Rechner gespeichert. Die Standardkonfiguration nutzt bereits `octohub:auto`. [Mehr erfahren](https://octomind.run/hub).

**Eigener Schlüssel** — wähle deinen Anbieter in `octomind configure`. Willst du es stattdessen von Hand einrichten, setze die Umgebungsvariable des Anbieters (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) und verweise in den Modelltabellen darauf. Das Komprimierungsprofil steht standardmäßig ebenfalls auf `octohub:auto`, ändere also beide:

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

Details zu Anbietern und Overrides je Rolle: [Anbieter & Modelle](doc/usage/04-providers.de.md).

## Konfiguration

Die Konfiguration liegt unter macOS und Linux in `~/.local/share/octomind/config/config.toml` und unter Windows in `%LOCALAPPDATA%/octomind/config/`. Mit `OCTOMIND_DATA_DIR` änderst du das Datenverzeichnis.

```bash
octomind config --show       # aktuelle Konfiguration anzeigen
octomind config --validate   # Konfiguration validieren
```

Jeden Wert kannst du mit `-c` für einen einzelnen Lauf überschreiben:

```bash
octomind run -c max_identical_rounds=0
```

Prüfe unter Unix, dass der laufende Prozess Octomind 0.80.2 oder neuer ist; ältere Versionen beenden sich bei SIGHUP womöglich.
Sende dann `kill -HUP <pid>` an ein laufendes `octomind run`, `octomind acp` oder `octomind server`, um
[die Konfiguration ohne Neustart neu zu laden](doc/usage/03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix).

Vollständige Referenz: [Konfigurationsreferenz](doc/reference/03-config-reference.de.md) · [Umgebungsvariablen](doc/reference/04-environment-variables.de.md).

### Sitzungsbefehle

| Befehl | Beschreibung |
|---|---|
| `/help` | Alle Befehle anzeigen |
| `/info` | Tokenverbrauch und Kosten |
| `/model anthropic:claude-sonnet-5-5` | Modell mitten in der Sitzung wechseln |
| `/role developer` | Zu einer konfigurierten Rolle oder einem Tap-Agenten wechseln |
| `/new Review auth` | Neue Sitzung starten (Titel optional) |
| `/done` | Kontextkomprimierung erzwingen (mit dem Besydr-Plugin startet auch die Extraktion von Lektionen) |
| `/exit` | Sitzung beenden |

Vollständige Liste: [Sitzungsbefehle](doc/reference/02-session-commands.de.md).

### Telemetrie

Octomind meldet anonyme Nutzungsdaten: welche Befehle, Tools und Modelle genutzt werden, dazu Laufzeiten, Tokenzahlen, Fehlerarten sowie Quelldatei und Zeile in Octomind, an denen ein Panic ausgelöst wurde. Es sendet niemals deinen Code, Prompts, Dateipfade, Tool-Argumente oder Werte von Umgebungsvariablen. Der erste Lauf in einem Terminal weist einmal darauf hin, dass Telemetrie aktiv ist, und `OCTOMIND_TELEMETRY=log` gibt die Daten aus, statt sie zu senden. Abschalten kannst du sie auf drei Wegen:

```bash
export DO_NOT_TRACK=1          # der toolübergreifende Standard, wird zuerst beachtet
export OCTOMIND_TELEMETRY=0    # für nachfolgende Befehle in dieser Shell
# oder setze `telemetry = false` in config.toml
```

Genaue Feldliste: [Telemetrie](doc/reference/04-environment-variables.de.md#telemetrie).

## Dokumentation

| Einstieg | Vertiefung | Integration | Referenz |
|---|---|---|---|
| [Installation](doc/usage/01-installation.de.md) | [Rollen](doc/usage/06-roles.de.md) | [WebSocket-Server](doc/integration/01-websocket-server.de.md) | [CLI](doc/reference/01-cli-reference.de.md) |
| [Schnellstart](doc/usage/02-quickstart.de.md) | [Workflows](doc/usage/09-workflows.de.md) | [ACP-Protokoll](doc/integration/02-acp-protocol.de.md) | [Konfiguration](doc/reference/03-config-reference.de.md) |
| [Konfigurieren](doc/usage/03-configuration.de.md) | [Komprimierung](doc/usage/08-compression.de.md) | [Daemon & Hooks](doc/integration/03-daemon-and-hooks.de.md) | [Sitzungsbefehle](doc/reference/02-session-commands.de.md) |
| [Anbieter & Modelle](doc/usage/04-providers.de.md) | [Guardrails](doc/usage/18-guardrails.de.md) | [Editor-Integration](doc/usage/12-editor-integration.de.md) | [Umgebungsvariablen](doc/reference/04-environment-variables.de.md) |

Vollständiger Index: [doc/README.md](doc/README.de.md) · Online: [octomind.run/docs](https://octomind.run/docs/).

## Mitmachen

Am meisten helfen **Agenten und Skills**. Eine Kardiologin könnte den Skill `doctor-medication-info` veröffentlichen, ein Steueranwalt `lawyer-us-law`, eine Sicherheitsforscherin `security-code-review`. Es braucht nur eine `SKILL.md`-Datei, und alle mit diesem Problem bekommen einen Agenten, der das Fachgebiet kennt.

- [So schreibst du einen Tap-Agenten](https://github.com/muvon/octomind-tap)
- [Offene Issues](https://github.com/muvon/octomind/issues)

Code-Beiträge sind ebenfalls willkommen. Richte die Hooks ein und führe das Gate aus, bevor du pushst:

```bash
pip install pre-commit && pre-commit install
make dev    # Formatprüfung, check, Clippy auf 4 Feature-Sets, Debug-Tests
```

Commits folgen [Conventional Commits](https://www.conventionalcommits.org). Vollständiger Leitfaden, Architekturüberblick und Code-Konventionen: [CONTRIBUTING.md](CONTRIBUTING.md) · Interna: [Architektur](doc/dev/02-architecture.de.md).

Für die Teilnahme an der Community gilt unser [Verhaltenskodex](CODE_OF_CONDUCT.md). Melde Schwachstellen vertraulich gemäß der [Sicherheitsrichtlinie](SECURITY.md).

## Lizenz

Apache License 2.0 — siehe [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> von <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Website</a> · <a href="https://octomind.run/docs/">Dokumentation</a>
</div>
