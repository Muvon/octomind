# Deinem Team einen wiederverwendbaren Release-Review-Agenten geben

Verpacke einen Release-Review-Agenten als Tap (Ordner oder Git-Repository mit Agenten), damit jedes Release-Review im Team dieselbe Checkliste nutzt. Das ganze Team installiert ihn, und die Checkliste enthält die Details zu Rollout und Rollback.

## Das Problem

Ein Teammitglied weiß, welche Release-Details zählen, aber dieses Wissen steckt in dessen Prompts und Review-Kommentaren. Andere bitten um ein
Release-Review und bekommen verschiedene Checklisten, denen Rollout- oder Rollback-Details fehlen. Lege die Review-Methode in einen benannten
Agenten, den alle installieren können, und halte den Produktnamen jedes Teams außerhalb des geteilten Manifests.

## Was du einrichtest

- [Tap-Gerüst und Registrierung](../integration/04-tap-system.de.md) mit `octomind tap init`.
- [Ein Agentenmanifest](../integration/04-tap-system.de.md), über seinen Namen angesprochen.
- [Umgebungseingaben im Manifest](../integration/04-tap-system.de.md) mit `{{ENV:TEAM_PRODUCT}}`.
- [Interaktive und gepipte Sitzungen](../usage/05-sessions.de.md) mit demselben Agenten.
- [Verteilen und Entfernen von Taps](../integration/04-tap-system.de.md) über GitHub oder ein lokales Verzeichnis.

## Voraussetzungen

Nutze Bash unter macOS oder Linux. Prüfe Octomind und deine bestehende Anmeldung:

```bash
octomind --version
octomind login
octomind config --validate
```

Die Tap-Initialisierung nutzt Git und ein heruntergeladenes Gerüst aus dem eingebauten `muvon/tap`. Der Validator des Gerüsts kann Bash und Python
mit TOML-Unterstützung verlangen. Prüfe das vorher:

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

Nutze für diese Prüfung Python 3.11 oder neuer. Für den ersten Download des Gerüsts brauchst du Netzzugang. Um über GitHub zu teilen, melde dich im
Browser bei GitHub an und folge der
[Anleitung zum Anlegen eines Repositorys](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository).
Die lokalen Schreibschritte verlangen kein GitHub-Token.

## Schritte

### 1. Den Tap unter deinem Kontonamen anlegen

Führe dies aus einem übergeordneten Verzeichnis deiner Projekte aus. Gib am Prompt deinen GitHub-Nutzernamen ein. `release-kit` ist der kurze
Repository-Name des Taps; `release-reviewer` ist der Agent, den du in den Schritten 2 und 3 anlegst. Das sind Ressourcen, die du erzeugst, kein schon
vorhandener öffentlicher Tap.

Der Befehl legt `./octomind-release-kit` an, prüft das gerenderte Gerüst, initialisiert sein Git-Repository und registriert es lokal. Er erzeugt einen
Starter-Agenten unter `agents/release-reviewer/default.toml`. Achte in seiner Ausgabe auf Verzeichnis und Agentennamen.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. Finden, wo der Agent hingehört

Der Starter-Agent ist `agents/release-reviewer/default.toml` im Tap. Das Verzeichnis `release-reviewer` ist der Namensraum des
Agenten (der Name, den seine Skills und Varianten teilen). Die Datei `default.toml` ist sein Basis-Agent, das Tag, das du
startest, ist also `release-reviewer`. Release-Review-Skills kommen unter `agents/release-reviewer/skills/`. Fähigkeiten,
Abhängigkeits-Installer, Workflows und Agent-Plugins haben eigene Verzeichnisse auf oberster Ebene. Dieser Agent braucht nur
sein Manifest, weil du die Release-Notiz im Gespräch lieferst.

Sieh dir den erzeugten Starter an, bevor du ihn ersetzt:

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. Die Release-Review-Methode speichern

Ersetze `octomind-release-kit/agents/release-reviewer/default.toml` durch dieses vollständige Manifest. Speichere es, bevor du den Agenten das erste
Mal ausführst, damit die erste Cache-Kopie deine Anweisungen enthält.

Die Kommentarzeilen `Title` und `Description` beschreiben den Agenten, wenn jemand nach einem sucht. Octomind setzt das `name`
der ersten Rolle auf das Tag aus dem Verzeichnis, halte den Namen, den du schreibst, also passend zum Pfad.

`TEAM_PRODUCT` ist eine nicht geheime Eingabe. Die Ersetzung setzt ihren Wert direkt in den Prompt; nutze das Feld nicht für Zugangsdaten. Lasse ein
Modellprofil weg, damit jeder Installierende sein Modell selbst wählt.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. Die Produkteingabe liefern und den Agenten starten

Nutze für den ersten Lauf den Beispielwert. Jedes Teammitglied kann einen anderen exportieren, ohne den Tap zu ändern. Dieselbe Eingabe erscheint in
der Willkommensmeldung und gibt dir vor dem ersten Senden eine sichtbare Ersetzungsprüfung.

Ist die Variable nicht gesetzt, kann Octomind dich nach einem Wert fragen und ihn in der `.env` des aktuellen Verzeichnisses
speichern. Vorheriges
Exportieren vermeidet Eingabeabfragen auch bei gepipten Läufen. Nutze einfachen Text ohne TOML-Begrenzungszeichen.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. Die Review-Methode ausprobieren

Tippe diese absichtlich unvollständige Release-Notiz. Warte das Review ab, bevor du `/info` und `/exit` eingibst.

Erwarte die vier verlangten Überschriften und Fragen zu den fehlenden Belegen für Rollout, Verifikation und Rollback. `Needs details` ist das verlangte
Urteil. Das sind Abnahmekriterien für den Prompt, keine garantierte Modellausgabe. Mit `/info` bestätigst du, dass die aktive Rolle
`release-reviewer` ist.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. Prüfen, dass die Eingabe sich unabhängig vom Manifest ändern kann

Führe ein zweites Review mit anderem Produktnamen und vollständiger Notiz aus. Das Modell sollte die gelieferten Belege unter denselben
Überschriften bewerten. Es sollte nicht behaupten, den gestuften Rollout oder die Rollback-Übung selbst durchgeführt zu haben.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. Das Manifest veröffentlichen und auf einem anderen Rechner installieren

Lege auf GitHub unter dem Konto aus Schritt 1 ein Repository genau mit dem Namen `octomind-release-kit` an. Füge dein
`agents/release-reviewer/default.toml` unter demselben relativen Pfad nach GitHubs
[Upload-Anleitung](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository) hinzu. Speichere die
Änderung im Repository. Das eine Manifest reicht für diesen Agenten; es verweist auf keine Gerüstdateien.

Nutze für dieses Beispiel ein öffentliches Repository. Gib auf einem zweiten Rechner mit installiertem, angemeldetem Octomind den Nutzernamen der
veröffentlichenden Person ein und installiere. Der Installer bildet `user/release-kit` auf GitHub auf `user/octomind-release-kit` ab.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. Die Installation entfernen, wenn du fertig bist

Verlasse zuerst die Sitzung. Entferne in derselben Shell mit gesetztem `TAP_OWNER` den Tap und sieh dir die Registrierungsliste an. Das Entfernen
eines lokalen Taps lässt sein Quellverzeichnis stehen. Das eines GitHub-Taps lässt den Klon auf der Disk. Keines leert gecachte Agentenmanifeste, das
bloße Entfernen der Registrierung prüft also nicht, dass das Tag nicht mehr laufen kann.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## Prüfen, ob es funktioniert

Halte auf deinem Schreibrechner den lokalen Tap registriert. Hast du ihn in Schritt 8 entfernt, stelle ihn zuerst wieder her mit
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`. Sende dann ein kleines Review:

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

Suche die vier Überschriften, die fehlenden Details und `Needs details`. Bestätige die Produktersetzung getrennt über die interaktive
Willkommensmeldung. Vergleiche dieselbe Eingabe auf dem zweiten Rechner, um das geteilte Verhalten zu prüfen.

## Skill oder Variante

Ein Agent deckt ein ganzes Arbeitsgebiet ab und macht die Arbeit selbst. Ein Spezialgebiet darin (ein Verfahren, ein Format, eine Rechtsordnung,
eine Plattform) ist ein Skill im Namensraum des Agenten. Das ist der Standard, und so ist der Community-Tap aufgebaut: 36 Basis-Agenten, Hunderte
Skills im eigenen Namensraum, keine Varianten.

Eine Variante (`<namespace>:<variant>`) ist die Ausnahme. Sie ist für einen privaten Tap und nur, wenn ein Skill die Aufgabe nicht schafft.
Entscheide in dieser Reihenfolge:

1. Braucht der Agent zusätzliche Anweisungen für ein Verfahren, Format, eine Rechtsordnung oder Plattform? Schreibe einen Skill.
2. Braucht er zusätzliche Tools neben denen des Basis-Agenten? Schreibe einen Skill, der sie mit `capabilities:` im Frontmatter mitbringt.
3. Braucht er eigenen System-Prompt und eigene Identität, eigene Fähigkeiten (weniger oder andere Tools), eigenes Modell oder eigene Sicherheitsregeln? Schreibe eine Variante.

Den Aufbau beider zeigt das [Tap-System](../integration/04-tap-system.de.md#skill-oder-variante).

## Varianten

- **Lokal teilen.** Gib einem Teammitglied das Tap-Verzeichnis. Es kann ihn ohne Veröffentlichen mit `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` registrieren.
- **Ein anderes Modell nutzen.** Füge dem Befehl `-m octohub:auto` hinzu oder konfiguriere eine reine Modellnamen-Zuordnung `[taps]` wie in der Tap-Anleitung. Ein Manifest mit ausdrücklichem Rollenmodell hat Vorrang vor der Zuordnung.
- **Ein anderes Arbeitsgebiet.** Kopiere die Methode in ein neues `agents/<name>/default.toml`, passe den ausdrücklichen Rollennamen an und liefere eine zur Domäne deines Teams passende Checkliste.
- **Ein Spezialgebiet.** Füge einen eigenen Skill unter `agents/release-reviewer/skills/<skill>/SKILL.md` hinzu; er gilt für den Basis-Agenten und alle Varianten des Namensraums.
- **Eine Variante.** Nur wenn ein Skill es nicht schafft (siehe oben): füge `agents/release-reviewer/strict.toml` hinzu, ein eigenes vollständiges Manifest. Starte ihn mit `octomind run release-reviewer:strict`; `octomind run release-reviewer` startet weiter den Basis-Agenten.

## Fehlersuche

**Die Initialisierung lehnt das Ziel ab.** Wähle ein leeres Ziel mit `--dir ./release-kit-draft` oder nutze dein vorhandenes Tap-Verzeichnis. Die
Initialisierung lehnt nicht leere Verzeichnisse und schon registrierte Tap-IDs ab.

**Nach einer Änderung läuft der alte Prompt.** Das Tag hat einen eigenen Manifest-Cache, auch bei lokalen Symlinks. Entferne nur
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml` und starte eine neue Sitzung. `cache_ttl_hours = 0` allein erlaubt
noch eine veraltete Antwort, während im Hintergrund aufgefrischt wird.

**Die Produkteingabe ist falsch oder der Lauf fragt danach.** Exportiere `TEAM_PRODUCT` in der startenden Shell. Prüfe auf eine spätere Zuweisung in
der `.env` auf Nutzer- oder Projektebene, die exportierte Werte überschreiben kann. Eine ausdrücklich leere Umgebungsvariable gilt als leere
Eingabe; sie löst keine Abfrage aus.

**Die GitHub-Installation findet den Agenten nicht.** Prüfe das Repository-Präfix `octomind-` und den exakten Pfad
`agents/release-reviewer/default.toml`. Andere Taps können denselben Agentennamen überdecken, und der Manifest-Cache kann eine frühere Auflösung
bewahren. Sieh dir `octomind tap` und das gecachte Manifest des Tags an, bevor du den Prompt erneut änderst.

## Siehe auch

- [Tap-System](../integration/04-tap-system.de.md)
- [Rollen](../usage/06-roles.de.md)
- [Sitzungen](../usage/05-sessions.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Umgebungsvariablen](../reference/04-environment-variables.de.md)
