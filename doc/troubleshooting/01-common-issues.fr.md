# Problèmes courants et dépannage

Dépannez Octomind quand l’installation, l’authentification, la configuration, les outils MCP ou les sessions ne fonctionnent pas
comme prévu. Ce guide couvre aussi les restrictions du bac à sable et les problèmes de démarrage ACP/WebSocket.

## Installation

### Binaire introuvable

```text
octomind: command not found
```

Assurez-vous que le binaire est dans votre PATH :

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### Permission refusée

Pour un binaire téléchargé dans `~/.local/bin`, rendez-le exécutable :

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### Mauvaise architecture

Téléchargez le bon binaire pour votre plateforme. Sous Linux/macOS, vérifiez l’architecture :

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## Clés d’API

### Connexion OctoHub par défaut

Les profils de modèle principal et de compression livrés valent tous deux par défaut
`octohub:auto`, un modèle du hub Octomind. Connectez-vous-y :

```bash
octomind login
```

Une connexion réussie stocke votre clé du hub Octomind sous
`OCTOHUB_API_KEY` dans le `.env` utilisateur d’Octomind. Utilisez `octomind login --force`
pour remplacer une connexion existante. Sur une machine sans navigateur, affichez l’URL de confirmation :

```bash
octomind login --force --no-browser
```

### Clé introuvable

Pour une erreur d’authentification de fournisseur, vérifiez les variables nommées dans la configuration livrée :

| Fournisseur | Variable d’identifiant |
|---|---|
| OctoHub | `OCTOHUB_API_KEY` (écrite par `octomind login`) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS` (chemin du JSON d’identifiants) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

Par exemple, remplacez par la clé émise par votre fournisseur :

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Voir [Variables d’environnement](../reference/04-environment-variables.fr.md) pour la mise en place propre à chaque fournisseur.
L’ordre de chargement est : environnement du processus → `<data-root>/config/.env` → `.env` du répertoire de lancement ; les valeurs ultérieures l’emportent.
`OCTOMIND_CONFIG_PATH` ne déplace pas le `.env` utilisateur. Si une nouvelle connexion semble toujours sans effet,
vérifiez si le `.env` du projet remplace `OCTOHUB_API_KEY`.

Vérifiez la configuration actuelle :

```bash
octomind config --show
```

### Format de modèle invalide

Définir un modèle sans préfixe de fournisseur est refusé, par exemple :

```text
model must be in provider:model format
```

Utilisez un nom qualifié par le fournisseur quand vous définissez le modèle :

```bash
octomind config --model octohub:auto
```

Pour la forme actuelle des profils TOML et les règles d’héritage, voir
[Profil de modèle et format du fournisseur](02-migration-guide.fr.md#format-des-profils-de-modèle-et-des-fournisseurs).

## Configuration

### La validation de la configuration échoue

```bash
octomind config --validate
```

Les causes courantes sont des champs obligatoires manquants, un TOML invalide ou des valeurs hors plage. Comparez votre fichier avec
[le gabarit de configuration par défaut](../../config-templates/default.toml). La validation comprend :

| Champ | Valeurs acceptées |
|---|---|
| Le `name` de chaque profil de modèle résolu | Un nom accepté par la fabrique de fournisseurs |
| `max_session_tokens_threshold` | Au plus `2000000` ; `0` désactive la limite configurée |
| `timeout_seconds` d’un serveur MCP | `1`–`3600` secondes |
| `timeout` d’un webhook | `1`–`3600` secondes |

### La configuration ne se charge pas

Examinez les réglages chargés :

```bash
octomind config --show
```

Sous Linux/macOS, le défaut est `~/.local/share/octomind/config/config.toml`.
Voir [Chemins et journaux](#chemins-et-journaux) pour Windows et les surcharges de la racine des données.
L’en-tête de chemin de `config --show` affiche toujours le défaut de la racine des données ; il ne confirme pas un
`OCTOMIND_CONFIG_PATH` personnalisé. Pour vérifier une sélection personnalisée, définissez explicitement le chemin lors de la validation comme ci-dessous.

Octomind fusionne `config.toml` avec tous les autres fichiers `*.toml` du même
répertoire : `config.toml` d’abord, les autres par ordre alphabétique, puis les surcharges `mcp-*.toml` par ordre alphabétique.
Une sauvegarde `.toml` égarée peut donc changer les réglages chargés. Les entrées de tableau de même nom, comme les rôles et
les serveurs, sont remplacées par la dernière entrée, pas fusionnées champ par champ.

Remplacez le chemin du fichier de configuration (c’est le chemin complet d’un fichier `.toml`, pas d’un
répertoire : son répertoire parent sert ensuite à fusionner les fichiers `*.toml` voisins) :

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

Les anciennes configurations sont mises à niveau au démarrage avant la validation. Pour les sauvegardes, les mises à niveau manuelles et la reprise quand le chargement
échoue, suivez le [Guide de migration](02-migration-guide.fr.md).

## Outils MCP

### Outil introuvable

Sélectionnez les serveurs statiques par `server_refs` ou une correspondance `auto_bind` exacte.
Les sessions CLI interactives reçoivent aussi `schedule` et `monitor` ; cette attribution implicite n’ajoute pas `tap`.
Les outils MCP d’exécution et les capacités peuvent ajouter des outils pendant une session. La configuration livrée déclare trois serveurs
intégrés : `core`, `orchestration` et `runtime`. `filesystem` est un serveur compagnon externe, pas un serveur intégré ;
la seule référence d’un rôle ne le configure pas. Vérifiez la surface d’outils résolue :

```text
/mcp list
/mcp full
```

Avec `octocode` installé, ajoutez ce serveur et ce rôle personnalisé à un `reviewer.toml` voisin dans votre répertoire de configuration :

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

Démarrez le rôle personnalisé :

```bash
octomind run octocode-reviewer
```

Vous pouvez aussi ajouter `auto_bind = ["developer"]` dans le bloc du serveur pour le rattacher à ce nom de rôle exact. Les serveurs liés automatiquement reçoivent un joker de serveur quand la liste
d’autorisation du rôle n’est pas vide.

`server_refs` contrôle les serveurs statiques que le rôle peut voir. Une liste
`allowed_tools` vide est sans restriction ; quand elle n’est pas vide, elle doit aussi
accorder chaque outil voulu ou un joker de serveur correspondant.

### Le serveur ne répond pas

Examinez la couche MCP :

| Commande | Usage |
|---|---|
| `/mcp` ou `/mcp info` | Vue d’ensemble des serveurs |
| `/mcp list` | Noms des outils |
| `/mcp full` | Détails et schémas des outils |
| `/mcp health` | Contrôles d’état des serveurs |
| `/mcp dump` | Définitions d’outils à examiner |
| `/mcp validate` | Validation des schémas de paramètres |

```text
/mcp health
/mcp list
/mcp validate
```

Pour les erreurs de démarrage ou de poignée de main, activez la [journalisation de débogage](#mode-débogage) avant de redémarrer la session.

Pour les serveurs stdio, vérifiez que la commande est dans le PATH (remplacez par le binaire de
votre serveur) :

```bash
which octocode
```

### Permission d’outil refusée

Vérifiez `allowed_tools` dans la configuration de votre rôle :

| Motif | Signification |
|---|---|
| `"core:*"` | Tous les outils disponibles de `core` |
| `"filesystem:view"` | Seulement `view` du serveur `filesystem` configuré |
| `[]` | Aucun filtrage par liste d’autorisation des serveurs sélectionnés |

Utilisez l’exemple de rôle personnalisé ci-dessus pour accorder `octocode:*`. Pour voir quels schémas ont réellement atteint la session :

```text
/mcp full
```

## Taps et agents

### Agent introuvable

Les agents de tap sont désignés par tag : `developer`, l’agent de base de l’espace de noms `developer`, ou `acme:reviewer`, une
variante de l’espace `acme`. Si un tag est introuvable, listez les taps actifs et confirmez que le fichier d’agent
`agents/<name>/default.toml` (pour une variante, `agents/<namespace>/<variant>.toml`) existe. Un fichier `agents/<name>.toml`
directement sous `agents/` n’est pas un agent ; l’erreur nomme le chemin qu’il doit avoir. Une variante inconnue liste les agents
de son espace de noms.

```bash
octomind tap            # list active taps (no URL = list mode)
```

Le tap intégré par défaut (`muvon/tap`) est toujours présent comme dernier repli,
mais la résolution d’un tag exige tout de même que son manifeste et ses dépendances soient disponibles.
Pour un dépôt qui vous appartient, remplacez par son vrai propriétaire et nom de tap :

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### Demandes de saisie pour les champs à remplir du manifeste

La première fois que vous lancez un agent de tap, son manifeste peut demander des valeurs
`{{INPUT:KEY}}`. Les réponses sont persistées dans `<data-root>/inputs.toml` et réutilisées.
`{{ENV:KEY}}` dans le manifeste lit l’environnement ; si la variable n’est pas définie, il la demande et enregistre la réponse dans le
`.env` du répertoire de lancement. Une valeur d’environnement explicitement vide est acceptée. Une capacité listée ne demande jamais rien : tant
qu’une clé référencée par son câblage est non définie ou vide, octomind la saute et l’agent tourne sans ses outils ; définissez la clé
et démarrez une nouvelle session pour la charger. `{{CWD}}` est le répertoire de travail à l’exécution.

Si une exécution déléguée signale une entrée manquante, lancez ce rôle en interactif une fois pour fournir ses valeurs de manifeste :

```bash
octomind run developer
```

Utilisez le tag exact de l’erreur si elle nomme un autre rôle.

## Sessions

### La session ne reprend pas

Les sessions sont stockées dans `<data-root>/sessions/`. Depuis une session interactive, vérifiez :

```text
/list
```

Reprenez par le nom :

```bash
octomind run --resume my-session
```

Si vous avez oublié le nom, reprenez la session la plus récente du répertoire de travail
courant :

```bash
octomind run --resume-recent
```

`--resume` seul ouvre un sélecteur de sessions dans un terminal ; les exécutions en pipe exigent un nom de session.
Sans tag de rôle explicite, la reprise restaure le rôle enregistré :

```bash
octomind run --resume
```

### L’entrée en pipe échoue

`run` prend un rôle ou un tag optionnel, pas un message. Passez le prompt en pipe ; `--format` accepte `plain` ou `jsonl` :

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

Un pipe vide échoue avec `No input provided via stdin`. Avec un stdin de terminal, `--format` exige une entrée en pipe
sauf si vous utilisez aussi `--daemon`.

### Consommation de tokens élevée

Surveillez avec :

```text
/info
```

Utilisez `/done` pour forcer la compression à la limite d’une tâche. La commande livrée `/run reduce` est une alternative
qui remplace l’historique de la session par la sortie de son rôle ACP :

```text
/done
```

```text
/run reduce
```

La compression automatique est déjà activée dans le gabarit. Pour rétablir son déclencheur livré, définissez cette clé dans la
table `[compression]` existante, avant les tables imbriquées comme `[compression.model]` :

```toml
[compression]
threshold = 120000
```

`0` désactive la compression automatique ; `/done` contourne toujours ses garde-fous de seuil et de temps de recharge. Les contrôles automatiques tournent aux
limites des appels d’API et des résultats d’outils ; atteindre le déclencheur ne garantit pas que la compression s’exécute aussitôt. Voir
[Compression](../usage/08-compression.fr.md) pour le comportement complet.

### Impossible d’envoyer à une session en marche

`send` exige une session vivante, pas seulement un fichier de session enregistré. Démarrez un démon nommé depuis un terminal :

```bash
octomind run --daemon --format jsonl -n my-daemon
```

Puis, dans un autre terminal sur le même hôte :

```bash
octomind send -n my-daemon "Summarize your current status."
```

`--daemon` seul reste interactif quand stdin est un terminal. Avec un stdin en pipe, `--format` est optionnel, mais le
prompt initial doit être non vide :

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

Les sessions CLI interactives démarrent aussi un écouteur de messages. Si le socket manque ou que la connexion échoue, vérifiez le
nom de la session, que le processus tourne toujours et que les deux terminaux utilisent le même répertoire d’exécution.
Sous Unix, les sockets vivent sous `$XDG_RUNTIME_DIR/octomind` (s’il n’est pas vide) ou `<system tmp>/octomind-<uid>`.
Les noms de sessions longs sont raccourcis et hachés pour tenir dans la limite de chemin du socket ; utilisez `send` au lieu de construire un chemin.
Windows utilise `\\.\pipe\octomind-<name>`.

## Transports

### La connexion WebSocket du navigateur renvoie 403

Une poignée de main avec un en-tête `Origin` doit correspondre exactement à une origine autorisée. Les clients natifs sans cet en-tête
en sont dispensés. Pour une application web servie à `http://localhost:3000` :

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

Répétez `--allow-origin` pour d’autres origines. Voir [Serveur WebSocket](../integration/01-websocket-server.fr.md)
pour le protocole client.

### ACP n’affiche pas d’invite interactive

ACP sert un protocole client sur stdio ; démarrez plutôt une session CLI interactive avec `run`. Pour un client ACP,
configurez cette invocation de l’exécutable :

```bash
octomind acp
```

Si le client ne parvient pas à s’initialiser, activez la journalisation de débogage avant de le lancer et examinez les fichiers journaux ACP ci-dessous.
Voir [Protocole ACP](../integration/02-acp-protocol.fr.md) pour les messages du protocole.

## Dépannage des plateformes et du bac à sable

Le bac à sable (`--sandbox` ou `sandbox = true` à la racine) s’applique à `run`, `server` et `acp` :

```bash
octomind run --sandbox
```

Lancez depuis le répertoire de projet que vous comptez modifier.

| Plateforme | Politique du système de fichiers |
|---|---|
| Linux (Landlock) | Les lectures restent sans restriction ; les écritures sont accordées au cwd, au répertoire d’exécution (sockets d’injection, fichiers PID) et, quand ils existent, à `~/.local/share`, `<config_dir>/octolib`, `~/.npm`, `/tmp`, `$TMPDIR`, `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/tty` et `/dev/pts`. |
| macOS (Seatbelt) | Écritures : cwd, `~/.local/share`, `<config_dir>/octolib`, le répertoire d’exécution, `~/.npm`, `/dev`, `/tmp`, `/private/tmp`, `/private/var/folders`. |
| Windows | Les demandes de bac à sable journalisent un avertissement et continuent sans restriction d’écriture du système. |

macOS refuse aussi la lecture de `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `~/.config/gcloud`, `~/.azure` et
`~/.config/op`. Sous Linux, ces chemins ne sont protégés en écriture que s’ils sont hors des répertoires accordés ; un lancement
depuis votre répertoire personnel accorde les écritures dans tout ce répertoire. Un `OCTOMIND_DATA_DIR` personnalisé hors des
chemins autorisés ne reçoit pas automatiquement de droit d’écriture.

### Linux : le bac à sable ne fonctionne pas

Landlock exige un noyau 5.13+ :

```bash
uname -r  # Check kernel version
```

Sur les noyaux plus anciens, Octomind n’échoue pas. Il tourne avec des restrictions partielles, ou sans aucune si le noyau n’applique pas
Landlock. Le journal de niveau info indique lequel des deux.

### macOS : permissions du bac à sable

Seatbelt peut bloquer certaines opérations (dont la lecture des répertoires d’identifiants
listés ci-dessus). Vérifiez le chemin de fichier configuré et déplacez les sorties de projet à écrire sous le cwd.
L’invocation en bac à sable ci-dessus reproduit les mêmes restrictions pour les processus MCP enfants.

### Windows : problèmes de chemins

La racine des données par défaut vient du Local AppData de Windows, avec repli sur
`%USERPROFILE%\AppData\Local\octomind`. Assurez-vous que les barres obliques inverses des chemins TOML sont échappées, ou utilisez des chaînes littérales.
Par exemple, dans un bloc de serveur MCP stdio existant :

```toml
command = 'C:\Tools\octocode.exe'
```

## Mode débogage

Activez la journalisation détaillée :

```text
/loglevel debug
```

Pour les diagnostics au démarrage, définissez le champ racine dans votre configuration existante avant de redémarrer la CLI, le client ACP ou le serveur :

```toml
log_level = "debug"
```

### Chemins et journaux

`<data-root>` vaut `~/.local/share/octomind` sous Linux/macOS et le répertoire `octomind` du Local AppData
sous Windows. `OCTOMIND_DATA_DIR` remplace cette racine. Les sockets d’exécution restent dans le répertoire d’exécution ou temporaire de l’hôte.

| État | Emplacement |
|---|---|
| Configuration | `<data-root>/config/config.toml` ; `OCTOMIND_CONFIG_PATH` sélectionne un autre fichier et son répertoire voisin |
| Identifiants partagés | `<data-root>/config/.env` |
| Sessions | `<data-root>/sessions/` |
| Entrées de manifestes | `<data-root>/inputs.toml` |
| Journaux CLI | Sortie du terminal |
| Journaux WebSocket | `<data-root>/logs/websocket-debug.log` |
| Journaux ACP | `<data-root>/logs/acp-debug.log` |
| Erreurs ACP | `<data-root>/logs/acp-errors.jsonl` |

Pour une racine de données séparée, définissez-la avant de lancer Octomind :

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

Lisez les journaux ACP sous Linux/macOS avec :

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## Voir aussi

- [Variables d’environnement](../reference/04-environment-variables.fr.md) — liste complète des clés d’API par fournisseur
- [Outils MCP](../usage/07-mcp-tools.fr.md) — configurer les serveurs et outils MCP
- [Outils locaux](../usage/17-local-tools.fr.md) — outils exécutables du projet dans `.agents/tools/`
- [Compression](../usage/08-compression.fr.md) — fonctionnement de la compression automatique du contexte
- [Guide de migration](02-migration-guide.fr.md) — mises à niveau, sauvegardes et reprise
