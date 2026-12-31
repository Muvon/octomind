# Octomind-Dokumentation: Open-Source-CLI für KI-Coding-Agenten

Octomind ist ein Open-Source-KI-Coding-Agent und eine Agenten-Laufzeit für das Terminal: eine Rust-Binary, die mit dem Modell
deiner Wahl arbeitet. Seine Tools bezieht er von MCP-Servern. Diese Anleitungen zeigen, wie du ihn installierst, konfigurierst
und betreibst und wie du an seinem Rust-Code arbeitest. Beginne mit einer Terminalsitzung und mach dann mit Automatisierung,
Integrationen und Entwicklung weiter.

## Hier anfangen

Installiere die Binary und melde dich bei deinem Octomind-Konto an. Die Standardkonfiguration bezieht ihre Modelle vom
Octomind-Hub:

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` bittet dich, einen Code im Browser und in der CLI zu bestätigen, und speichert dann den Hub-Schlüssel in
Octominds eigener `config/.env` und deine Kontodaten in `config/auth.json`. Deine Modellwahl ändert es nicht. Neue
Konfigurationen nutzen `assistant` als Standard-Agent und `octohub:auto` als Modellnamen. Die vollständige Einrichtung
findest du unter [Installation](usage/01-installation.de.md) und [Schnellstart](usage/02-quickstart.de.md).

## Konfigurieren

Bevor du Rollen oder Tools hinzufügst, sieh dir deine Konfiguration an und prüfe sie auf Fehler:

```bash
octomind config --show
octomind config --validate
```

Die Standardkonfiguration liegt unter `~/.local/share/octomind/config/` auf Linux/macOS und `%LOCALAPPDATA%/octomind/config/`
unter Windows. Setze `OCTOMIND_DATA_DIR`, um alle Daten von Octomind in einem anderen Ordner abzulegen:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

Wie Dateien zusammengeführt und Werte überschrieben werden, steht unter [Konfiguration](usage/03-configuration.de.md); wie du
Anbieter-Zugangsdaten selbst hinterlegst, unter [KI-Anbieter](usage/04-providers.de.md#eigene-schlüssel-mitbringen).

## Betreiben

Eine benannte interaktive Sitzung anlegen oder fortsetzen:

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

In einer Sitzung listest du die Befehle auf und siehst, welche Tools aktiv sind:

```text
/help
/mcp
/exit
```

Für Automatisierung leitest du den Prompt über stdin und wählst die Ausgabe `plain` oder `jsonl`:

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

Das Argument von `octomind run` ist der zu startende Agent, die Nachricht geht also über stdin. Siehe [Daemon &
Hooks](integration/03-daemon-and-hooks.de.md) für dauerhafte Worker und [Workflows](usage/09-workflows.de.md) für mehrstufige
Läufe.

## Benutzerhandbuch

| Dokument | Beschreibung |
|----------|-------------|
| [Installation](usage/01-installation.de.md) | Empfohlene Einrichtung, alternative Installationen und Shell-Vervollständigungen |
| [Schnellstart](usage/02-quickstart.de.md) | Erste Sitzung, häufige Befehle und nicht-interaktive Nutzung |
| [Konfiguration](usage/03-configuration.de.md) | Speicherorte, Zusammenführen, Modelle, Rollen und MCP-Server |
| [Anbieter](usage/04-providers.de.md) | Octomind-Hub, Anbieter-Zugangsdaten, Modellwahl und lokale CLI-Backends |
| [Sitzungen](usage/05-sessions.de.md) | Interaktive Sitzungen, Persistenz und multimodale Eingabe |
| [Rollen](usage/06-roles.de.md) | Rollen, Prompts, Berechtigungen und Tool-Zugriff |
| [MCP-Tools](usage/07-mcp-tools.de.md) | Eingebaute Tools und Tool-Verwaltung zur Laufzeit |
| [Komprimierung](usage/08-compression.de.md) | Automatische Kontextkomprimierung |
| [Workflows](usage/09-workflows.de.md) | Mehrstufige KI-Verarbeitungsabläufe |
| [Befehle & Agenten](usage/10-commands-and-layers.de.md) | Eigene Befehle, Agenten und Prompts |
| [Strukturierte Ausgabe](usage/11-structured-output.de.md) | JSON-Schema-Ausgabe für Automatisierung |
| [Editor-Integration](usage/12-editor-integration.de.md) | Einrichtung für Neovim, Zed und JetBrains |
| [Lernen](usage/13-learning.de.md) | Lehren aus früheren Sitzungen, geliefert vom Besydr-Plugin |
| [Besydr-Plugin](usage/14-supervisor.de.md) | Abschlussprüfungen, Pläne und kürzere Tool-Ergebnisse, geliefert vom Besydr-Plugin |
| [Skills](usage/15-skills.de.md) | Selbstaktivierende Skills und Validatoren |
| [Token-Effizienz](usage/16-token-efficiency.de.md) | Wie Octomind den Kontext klein hält und was du einstellen kannst |
| [Lokale Tools](usage/17-local-tools.de.md) | Projektlokale Skripte als MCP-Tools |
| [Guardrails](usage/18-guardrails.de.md) | Projektregeln, die Tool-Aufrufe blockieren, und Skripte, die Ergebnisse prüfen |

## Integrationshandbuch

| Dokument | Beschreibung |
|----------|-------------|
| [WebSocket-Server](integration/01-websocket-server.de.md) | Entfernte Sitzungen über WebSocket |
| [ACP-Protokoll](integration/02-acp-protocol.de.md) | Integration über das Agent Client Protocol |
| [Daemon & Hooks](integration/03-daemon-and-hooks.de.md) | Lang laufende Sitzungen und Webhook-Listener |
| [Tap-System](integration/04-tap-system.de.md) | Register für Agenten, Skills, Fähigkeiten und Workflows |
| [Plugins](integration/05-plugins.de.md) | Referenz zum Schreiben eines Plugins: Ereignisse, Effekte und Konfiguration |
| [Fremde Engines](integration/06-outside-engines.de.md) | Ein Client für Claude Code, Codex, Antigravity, OpenCode und Pi |
| [Anmelden mit Octomind](integration/07-login-with-octomind.de.md) | Leute melden sich auf deiner Website mit ihrem Octomind-Konto an |

## Anwendungsfälle

| Dokument | Beschreibung |
|----------|-------------|
| [CI/CD-Code-Review](use-cases/01-ci-cd-code-review.de.md) | Automatisches Review mit strukturierter Ausgabe |
| [Ereignisgesteuerter Agent](use-cases/02-event-driven-agent.de.md) | Daemon-Sitzungen, angestoßen durch Webhooks |
| [Eigener Workflow](use-cases/03-custom-development-workflow.de.md) | Mehrstufige Entwicklungsabläufe |
| [Web-Dashboard](use-cases/04-web-dashboard-integration.de.md) | Sitzungen über WebSocket einbetten |
| [Multi-Agent-Delegation](use-cases/05-multi-agent-delegation.de.md) | Arbeit an spezialisierte Agenten delegieren |
| [Dynamische MCP-Server](use-cases/06-dynamic-mcp-servers.de.md) | Tool-Server zur Laufzeit konfigurieren |
| [Geplante Aufgaben](use-cases/07-scheduled-tasks.de.md) | Zeitgesteuerte Nachrichten und wiederkehrende Arbeit |
| [Lang laufende Entwicklung](use-cases/08-long-running-development.de.md) | Benannte Sitzungen und Fortsetzen |
| [Eigene Hooks](use-cases/09-custom-hooks.de.md) | Webhook-Integration mit Skripten |
| [Sicherer Agent: Sandbox & Guardrails](use-cases/10-safe-agent-sandbox-and-guardrails.de.md) | Zerstörerische Befehle blockieren und die Arbeit des Agenten prüfen |
| [Planbare KI-Ausgaben](use-cases/11-keep-ai-spend-predictable.de.md) | Ausgaben-Kontrollpunkte, Modelle je Rolle und Nutzungsberichte |
| [„Fertig“ heißt fertig](use-cases/12-make-done-mean-done.de.md) | Abschlussprüfung, Planprüfungen und ein Test-Validator |
| [Projektkonventionen per Skills](use-cases/13-teach-project-conventions-with-skills.de.md) | Selbstaktivierende Skills und Konventions-Validatoren |
| [Aus früheren Sitzungen lernen](use-cases/14-learn-from-past-sessions.de.md) | Korrekturen in die nächste Sitzung mitnehmen |
| [Projektskripte als Tools](use-cases/15-expose-project-scripts-as-tools.de.md) | Den Agenten deine Prüfungen über lokale Tools ausführen lassen |
| [Agent bauen & teilen](use-cases/16-build-and-share-an-agent.de.md) | Einen Tap-Agenten erstellen, veröffentlichen und installieren |
| [Eine Codebasis verstehen](use-cases/17-understand-an-unfamiliar-codebase.de.md) | Belegtes Onboarding in ein unbekanntes Repo |
| [Privater Code, lokale Modelle](use-cases/18-private-code-with-local-models.de.md) | Private Rollen zu Ollama, andere in die Cloud leiten |
| [Zweitmeinung per Fan-out](use-cases/19-compare-models-with-parallel-fanout.de.md) | Parallele Zweige und ein Bewertungsschritt |
| [Recherche mit dynamischem Fan-out](use-cases/20-research-a-topic-with-dynamic-fanout.de.md) | Vom Planer gesteuerte parallele Untersuchungen |
| [Umsetzen-Prüfen-Reparieren-Schleife](use-cases/21-implement-review-fix-loop.de.md) | Begrenzter Graph-Workflow, bis das Review besteht |
| [Release Notes aus der Git-Historie](use-cases/22-release-notes-from-git-history.de.md) | Einfache Entwürfe und schemageprüfte Release-Daten |

## Entwicklerhandbuch

| Dokument | Beschreibung |
|----------|-------------|
| [Aus dem Quellcode bauen](dev/01-building-from-source.de.md) | Rust-Einrichtung und Entwicklungs-Builds |
| [Architektur](dev/02-architecture.de.md) | Quellmodule und interne Abläufe |
| [MCP-Server-Entwicklung](dev/03-mcp-server-development.de.md) | MCP-Server für Octomind bauen |
| [Lern-Benchmark](dev/05-learning-benchmark.de.md) | Was aus dem Lern-Benchmark wurde, seit Besydr das Lernen übernimmt |
| [Eine Engine hinzufügen](dev/06-adding-an-engine.de.md) | Ein weiteres Programmierprogramm anbinden, das eine Sitzung ausführen kann |

## Häufige Fragen

Findet die Shell die Binary nach der Standardinstallation nicht, füge das Installationsverzeichnis zum Pfad deiner aktuellen
Shell hinzu:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Kann der Login keinen lokalen Browser öffnen, gib stattdessen die URL aus:

```bash
octomind login --no-browser
```

Hängt ein Befehl mit Pipe, stelle sicher, dass sein Erzeuger stdin schließt; Octomind liest den ganzen Prompt, bevor es
startet. Bei Konfigurations- und Zugangsfehlern beginne mit `octomind config --validate` oben und den Anleitungen unten.

## Fehlerbehebung und Referenz

| Dokument | Beschreibung |
|----------|-------------|
| [Häufige Probleme](troubleshooting/01-common-issues.de.md) | Probleme bei Installation, Konfiguration, Anbietern und Sitzungen |
| [Migrationsanleitung](troubleshooting/02-migration-guide.de.md) | Alte Konfigurationen aktualisieren |
| [CLI-Referenz](reference/01-cli-reference.de.md) | CLI-Unterbefehle und Flags |
| [Sitzungsbefehle](reference/02-session-commands.de.md) | Interaktive Slash-Befehle |
| [Konfigurationsreferenz](reference/03-config-reference.de.md) | Konfigurationsfelder und Standardwerte |
| [Umgebungsvariablen](reference/04-environment-variables.de.md) | Zugangsdaten, Überschreibungen und Laufzeitvariablen |

## Siehe auch

- [Architektur](dev/02-architecture.de.md)
- [CLI-Referenz](reference/01-cli-reference.de.md)
- [Häufige Probleme](troubleshooting/01-common-issues.de.md)
- [GitHub-Repository](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Diskussionen](https://github.com/muvon/octomind/discussions)
- [Anbieter-Bibliothek](https://github.com/muvon/octolib)
- [OctoHub-Gateway](https://github.com/Muvon/octohub)
