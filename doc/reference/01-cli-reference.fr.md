# Référence de la CLI : commandes, options et drapeaux d’Octomind

Lancez des sessions, configurez Octomind et automatisez des workflows depuis votre shell. Chaque commande, option et argument, même caché, est décrit.

## Synopsis

```bash
octomind [COMMAND]
octomind COMMAND --help
```

La plupart des options se placent après leur sous-commande. L’option globale `-c/--config` peut précéder ou suivre une sous-commande ;
les interrupteurs booléens valent `false` par défaut, les valeurs optionnelles sont non définies et les options répétables une liste vide,
sauf mention contraire.

La sous-commande est optionnelle. Un simple `octomind` se comporte comme `octomind run` avec le tag par défaut configuré.

| Commande | Rôle |
|---------|---------|
| `run` | Démarrer une session d’IA interactive ou non (la commande principale). |
| `login` | Se connecter à un compte Octomind ou à un abonnement ChatGPT. |
| `configure` | Choisir en interactif un fournisseur, des identifiants et les modèles principal et de compression. |
| `server` | Démarrer un serveur WebSocket pour des sessions à distance. Voir [Serveur WebSocket](../integration/01-websocket-server.fr.md). |
| `acp` | Tourner comme agent Agent Client Protocol par stdio pour l’intégration dans un éditeur. Voir [Protocole ACP](../integration/02-acp-protocol.fr.md). |
| `config` | Créer, valider, afficher ou mettre à niveau la configuration. Voir [Référence de configuration](03-config-reference.fr.md). |
| `tap` | Ajouter un tap de registre (source d’agents), lister les taps actifs ou créer un nouveau tap avec `tap init`. |
| `untap` | Retirer un tap ajouté auparavant. |
| `vars` | Afficher les variables d’espaces réservés et leurs valeurs résolues. |
| `send` | Injecter un message dans une session nommée en cours. |
| `workflow` | Lister les workflows de taps ou en lancer un par nom ou fichier TOML local. Voir [Workflows](../usage/09-workflows.fr.md). |
| `completion` | Générer des scripts de complétion shell. |
| `complete` | Cachée : afficher les candidats de complétion en cache. |
| `help [COMMAND]...` | Aide générée par Clap, y compris des commandes imbriquées comme `help tap init`. |

### Surcharges globales de configuration

Utilisez `-c/--config KEY=VALUE` pour remplacer une valeur de configuration existante le temps d’une invocation. `KEY` est un chemin pointé, et
l’option peut être répétée. Les valeurs sont analysées comme des valeurs TOML quand c’est possible, sinon traitées en chaînes. Les clés
inconnues et les chemins traversant des tableaux sont des erreurs. Les index de tableaux ne sont pas gérés. Les surcharges ne sont pas enregistrées dans le fichier de configuration
et ne se combinent pas avec les sous-commandes `config` ou `configure`.

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

Le fichier de configuration global se trouve à `~/.local/share/octomind/config/config.toml` sous macOS et Linux
(`%LOCALAPPDATA%\octomind\config\config.toml` sous Windows). Remplacez le chemin de chargement avec `OCTOMIND_CONFIG_PATH`, ou
déplacez l’arborescence des données avec `OCTOMIND_DATA_DIR`. Voir [Variables d’environnement](04-environment-variables.fr.md) pour savoir comment le chargement
et l’enregistrement utilisent ces chemins.

### Rechargement de la configuration (Unix)

Sous Unix, confirmez que le processus en marche est Octomind 0.80.2 ou plus récent ; les versions plus anciennes peuvent s’arrêter sur SIGHUP.
Après avoir enregistré la configuration, utilisez `kill -HUP <pid>` sur un `octomind run`, `octomind acp` ou `octomind server` en marche.
Le même processus continue et les tours en cours gardent leur configuration. Les changements acceptés s’appliquent aux nouvelles sessions et au tour
suivant ; les changements refusés laissent active la dernière configuration acceptée. Windows ne gère pas ce signal. Voir
[rechargement de la configuration](../usage/03-configuration.fr.md#recharger-un-processus-en-marche-unix) pour les réglages qui exigent un redémarrage.

### Résolution du TAG

`run`, `server` et `acp` prennent un `TAG` optionnel :

- un **nom de rôle** : comparé aux `[[roles]]` de votre configuration. Un rôle du même nom qu’un agent de tap a priorité sur lui.
- un **nom d’agent de tap** (par exemple `developer`) : résolu par vos [taps](../integration/04-tap-system.fr.md) installés ; l’agent de base d’un espace de noms `<name>` est le fichier `agents/<name>/default.toml` d’un tap. Il en va de même pour `acp` et la commande `/role`. Le paramètre `role` de l’outil `tap` n’atteint que des agents de tap, un rôle de configuration n’y gagne donc jamais.
- une **variante** `<namespace>:<variant>` (par exemple `acme:reviewer`) : le fichier `agents/<namespace>/<variant>.toml` d’un tap privé. `<namespace>:default` est l’agent de base `<namespace>`. Une variante qu’aucun tap ne possède est une erreur qui liste les agents de son espace de noms. Une variante est l’exception ; une spécialité est une compétence ([Compétence ou variante](../integration/04-tap-system.fr.md#compétence-ou-variante)).
- omis : utilise le tag `default` de la configuration.

Priorité de résolution du modèle, de la plus haute à la plus basse : surcharge explicite à l’exécution > profil de rôle > correspondance de nom de tap > le
`[model]` principal obligatoire.

Seuls `run` et `workflow` acceptent `--format`. Tous deux n’acceptent que `plain` ou `jsonl` ; clap refuse toute
autre valeur.

## `octomind configure`

Un écran liste d’abord le hub Octomind (recommandé), puis tous les fournisseurs pris en charge, puis « Skip for now ». Tapez pour
filtrer, Entrée pour choisir, Échap agit comme Skip. La mise en place du hub réutilise `octomind login` et met le modèle principal
et le modèle de compression à `octohub:auto`. Les fournisseurs dont la clé est déjà présente sont listés en premier. Pour un fournisseur direct, la mise en place demande
en saisie masquée sa clé et toute autre variable requise manquante (une saisie vide redemande), puis propose une
liste de modèles filtrable avec une ligne « other » pour taper un ID de modèle. Les listes d’OpenRouter et d’Ollama Cloud sont récupérées dans
leurs catalogues publics ; en cas d’échec, vous tapez l’ID. Après le modèle principal, la mise en place demande `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]` ; Entrée le garde pour les deux, `n` ouvre un sélecteur pour le modèle de compression.

```bash
octomind configure
```

Seuls `[model].name` et `[compression.model].name` changent dans le fichier de configuration choisi ;
les commentaires et les autres réglages sont préservés. Les nouvelles configurations utilisent le modèle intégré. Les identifiants vont dans
`<data-dir>/config/.env` de portée utilisateur, avec des permissions réservées au propriétaire sous Unix, et jamais dans `config.toml`.
Skip laisse une configuration existante inchangée ; à la première exécution, il écrit le modèle par défaut. Le résumé final montre chaque
modèle, son fournisseur et si sa clé est présente.

Besydr, le programme qui vérifie le travail de l’agent, utilise deux modèles à lui, `octohub:auto` par défaut, qui ont besoin du hub. Après le choix de votre propre fournisseur, et seulement si Besydr est installé, la mise en place explique Besydr, affiche la ligne de `besydr config --check` et demande `Set up Besydr's models now? [y/N]` ; `y` lance `besydr configure`, Entrée passe. Le hub et Skip ne demandent rien. Quand la configuration contient un plugin `besydr` activé, le résumé a une ligne `besydr` : `on` avec le modèle, `off` avec la raison, `not installed yet`, ou `unknown` quand la vérification échoue.
Relancez `octomind configure`, utilisez `/model provider:model` pour une session ou modifiez le chemin de configuration affiché.

L’écran s’affiche aussi avant de créer une configuration manquante au premier lancement interactif de `octomind` ou `octomind run`.
stdin et stdout doivent tous deux être des terminaux, sans `--format` ni `--daemon`. Les autres commandes et les exécutions non
interactives gardent le comportement de configuration par défaut sans rien demander. `configure` explicite exige les deux terminaux ;
pour l’automatisation, utilisez `octomind config --model provider:model` et modifiez `config.toml`.

## `octomind login`

Se connecter au hub Octomind : vous confirmez un code dans le navigateur, et Octomind stocke votre clé du hub dans son fichier `.env`.

| Option | Description |
|------|-------------|
| `--force` | Se reconnecter même si la machine a déjà une session de compte. |
| `--no-browser` | Afficher l’URL de confirmation au lieu de tenter de l’ouvrir. |

```bash
octomind login
octomind login --force --no-browser
```

Utilisez `octomind login chatgpt` pour vous connecter avec un compte ChatGPT. Les modèles au préfixe `chatgpt:` utilisent le forfait ChatGPT du
compte connecté :

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

Ajoutez `--force` pour vous reconnecter ou `--no-browser` pour afficher l’URL d’autorisation au lieu de l’ouvrir. Voir la
[référence des fournisseurs](../usage/04-providers.fr.md#référence-des-fournisseurs) pour le préfixe `chatgpt:`.

## `octomind config [OPTIONS]`

Créer, valider, afficher ou mettre à niveau la configuration. Sans option, la commande crée une configuration par défaut si aucune
n’existe ; sinon la commande elle-même ne change rien.

Octomind charge la configuration avant d’exécuter la sous-commande, même `--show` ou `--validate` peut donc la créer ou la migrer.

**Options modifiantes** (appliquent les changements, puis enregistrent au chemin de configuration chargé) :

| Option | Description |
|------|-------------|
| `--model MODEL` | Définir le modèle au niveau racine (format `provider:model`). |
| `--log-level <none\|info\|debug>` | Régler le niveau de journalisation (insensible à la casse) ; toute autre valeur est une erreur. |
| `--mcp-providers <a,b,c>` | **Remplacer** la liste des serveurs MCP : efface tous les serveurs configurés, puis ajoute chacun des nommés en serveur `builtin` (délai 30 s). |
| `--mcp-server <name,key=value,...>` | Ajouter ou mettre à jour un serveur MCP. Voir [le détail du format `--mcp-server`](01-cli-reference.fr.md) plus bas. |
| `--system TEXT` | Écrire ou réinitialiser l’ancien champ racine `system`. Les prompts de session actuels viennent de `[[roles]].system`, préférez donc modifier le rôle. |
| `--markdown-enable BOOL` | Activer ou désactiver le rendu markdown. |
| `--markdown-theme THEME` | Définir le thème markdown (un des thèmes de `--list-themes`). |

**Options d’inspection et d’entretien :**

| Option | Description |
|------|-------------|
| `--show` | Afficher un résumé choisi (modèle, journalisation, rendu, rôles, identifiants et MCP), pas un vidage TOML complet. |
| `--validate` | Valider la configuration sans rien changer. |
| `--list-themes` | Lister les thèmes markdown disponibles. |
| `--upgrade` | Mettre à niveau et réécrire le fichier de configuration standard quand une migration est nécessaire. |

**Note sur `--api-key` :** l’analyseur accepte un argument `--api-key provider:key`, mais la voie de modification le refuse à
l’exécution : les clés d’API ne peuvent jamais être stockées dans le fichier de configuration, pour des raisons de sécurité. Définissez plutôt la variable
d’environnement du fournisseur ; les [Variables d’environnement](04-environment-variables.fr.md) listent les variables d’identifiants et donnent un exemple.

`--list-themes`, `--show`, `--validate` et `--upgrade` s’utilisent seules : en combiner une avec une autre d’entre elles ou avec une
option modifiante (dont `--api-key`) est refusé comme erreur d’usage. Les options à valeur prennent une valeur. `--markdown-enable` exige
`true` ou `false` ; `--system default` efface l’ancien prompt.

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` n’a pas de forme courte et prend une chaîne ; utilisez plutôt les identifiants d’environnement.

### Format de `--mcp-server`

`--mcp-server name,key=value,...` : le premier élément séparé par des virgules est le nom du serveur ; les autres sont des paires `key=value` :

| Clé | Signification |
|-----|---------|
| `type` | `http`, `stdio` ou `builtin` (défaut `http`). |
| `url` | URL du point de terminaison : **obligatoire** pour `http`. |
| `command` | Exécutable à lancer : **obligatoire** pour `stdio`. |
| `args` | Arguments séparés par des espaces d’une commande `stdio`. |
| `timeout` / `timeout_seconds` | Délai par opération en secondes (défaut `30`) ; la progression d’un appel d’outil réinitialise l’échéance d’inactivité, qui est suspendue pendant que l’utilisateur répond à une élicitation MCP. |

Le nom ne doit pas être vide et chaque option doit contenir `=`. Seul le premier `=` sépare la clé de la valeur, `url=http://localhost:9000/mcp?mode=read` et `args=--mode=read` gardent donc leurs valeurs intactes. Une saisie mal formée est signalée et rien n’est enregistré.

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**Exemples :**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

Démarrer une session d’IA interactive ou non.

| Option | Courte | Description |
|------|-------|-------------|
| `TAG` | | Nom de rôle ou tag d’agent de tap (par exemple `developer`, ou `acme:reviewer` pour une variante d’un tap privé). Utilise le `default` de la configuration (`assistant`) s’il est omis. |
| `--name NAME` | `-n` | Créer une session nommée, ou la reprendre si elle existe déjà. |
| `--resume [SESSION]` | `-r` | Reprendre par nom ; dans un TTY interactif, `--resume` seul ouvre le sélecteur des sessions récentes |
| `--resume-recent` | | Reprendre la session la plus récente du répertoire courant |
| `--format FORMAT` | | Mode de sortie : `plain` ou `jsonl` seulement ; les autres valeurs sont refusées. Non défini par défaut, ce qui donne `plain`. |
| `--model MODEL` | `-m` | Remplacer le modèle (format `provider:model`) |
| `--readonly` | | Démarrer une session en lecture seule : seuls les outils dont l’annotation MCP `readOnlyHint` est vraie sont proposés et peuvent tourner. Un outil sans indice compte comme modifiant, et les exécuteurs de shell déclarent `readOnlyHint: false`, il n’y a donc pas de shell. La session ne peut pas déléguer, et `/run` et `/workflow` sont refusés. Le mode dure toute la session et est restauré à la reprise, avec ou sans l’option ; `--readonly` à la reprise d’une session en écriture la rend en lecture seule à partir de là. En mode code, le catalogue d’outils ne liste que les outils en lecture seule. Cela restreint les outils que le modèle peut appeler ; les scripts que vous avez configurés (scripts `validate` de compétences, scripts de garde-fous, hooks) tournent toujours. |
| `--daemon` | | Garder la session en vie pour des messages injectés. Associez-le à `--format jsonl` pour un usage sans interface ; en TTY, l’usage reste possible en interactif. |
| `--sandbox` | | Restreindre les écritures au répertoire de travail. Voir [Bac à sable](#bac-à-sable). |
| `--hook NAME` | | Activer des hooks de webhooks par leur nom (définis dans la configuration `[[hooks]]`). Répétable. Voir [Démon et hooks](../integration/03-daemon-and-hooks.fr.md). |
| `--schema PATH` | | Chemin d’un fichier **objet** JSON Schema. Contraint la sortie du modèle à le respecter (sortie structurée). Le modèle résolu doit gérer la sortie structurée, sinon l’exécution échoue aussitôt. Voir la note plus bas. |

**Interactivité et `--format` :** `--format` n’est pas défini par défaut. S’il est omis et que stdin est un TTY, la session tourne en
**interactif**. Si `--format` est donné (`plain` ou `jsonl`) **ou** que stdin vient d’un pipe, la session tourne en
**non interactif** et lit la saisie sur stdin. En interne, un format non défini donne `plain`.

`run` n’a pas d’argument de message : son seul argument positionnel est `TAG`. Avec `--format`, une exécution sans démon exige
un stdin en pipe non vide ; un TTY produit une erreur. Reprendre sans tag explicite restaure le rôle enregistré.

**Mode démon :** `--daemon` garde la session en vie après un tour. Associez-le à `--format jsonl` pour un flux d’événements
sans interface. Attaché à un TTY sans `--format`, le démarrage utilise une saisie initiale vide et le terminal reste
interactif. Injectez d’autres messages avec [`octomind send --name <name>`](#octomind-send).

**Sortie structurée (`--schema`) :** passez le chemin d’un fichier **objet** JSON Schema pour contraindre la sortie du modèle. Le
schéma s’applique à chaque réponse de l’assistant pendant toute la vie de la session (sur plusieurs tours, reprises et mode
démon), tandis que les appels d’outils passent normalement en dessous. Si le modèle résolu déclare ne pas gérer la sortie structurée,
l’exécution échoue avant la requête au fournisseur. Le schéma est une surcharge d’exécution seulement et n’est pas persisté, repassez-le donc à la
reprise. Surtout utile avec `--format jsonl`. Un exemple prêt à l’emploi est livré à
[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).

**Exemples :**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

Démarrer un serveur WebSocket pour des sessions d’IA à distance.

| Option | Courte | Description |
|------|-------|-------------|
| `TAG` | | Nom de rôle ou d’agent de tap |
| `--host HOST` | | Adresse d’écoute (défaut : `127.0.0.1`) |
| `--port PORT` | `-p` | Port (défaut : `8080`) |
| `--sandbox` | | Restreindre les écritures au répertoire de travail. Voir [Bac à sable](#bac-à-sable). |
| `--allow-origin ORIGIN` | | Autoriser un en-tête `Origin` de navigateur ; répétable. Les origines non listées sont refusées ; les clients natifs sans `Origin` n’ont pas besoin d’entrée. |

**Exemples :**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

Tourner comme agent Agent Client Protocol par stdio (pour l’intégration dans un éditeur).

| Option | Courte | Description |
|------|-------|-------------|
| `TAG` | | Nom de rôle ou d’agent de tap |
| `--readonly` | | Comme `octomind run --readonly` : seuls les outils dont l’annotation MCP `readOnlyHint` est vraie sont proposés et peuvent tourner, et la session ne peut pas déléguer. |
| `--name NAME` | `-n` | Nom de session (utilisé quand le client crée une session) |
| `--resume SESSION` | `-r` | Reprendre une session précise par son nom |
| `--resume-recent` | | Reprendre la session la plus récente |
| `--model MODEL` | `-m` | Remplacer le modèle (format `provider:model`) |
| `--effort LEVEL` | | Remplacer le niveau de raisonnement : `none`, `low`, `medium`, `high`, `xhigh` ou `max`. Sans lui, les sessions utilisent le niveau configuré du rôle. Une session reprise sans l’option garde le niveau avec lequel elle a démarré. |
| `--sandbox` | | Restreindre les écritures au répertoire de travail. Voir [Bac à sable](#bac-à-sable). |

**Exemples :**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

Ajouter ou lister les taps de registre (sources d’agents à la Homebrew). Remplacez `myorg/my-tap` et le chemin local ci-dessous par votre
tap. `myorg/my-tap` se résout vers le dépôt `myorg/octomind-my-tap`.

| Argument | Description |
|----------|-------------|
| `TAP` | Identifiant du tap (format `user/repo`). Omettez-le pour lister tous les taps. |
| `PATH` | Chemin local optionnel. S’il est fourni, crée un lien symbolique au lieu de cloner depuis GitHub. |

**Exemples :**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

Créer un nouveau dépôt de tap à partir du squelette du tap par défaut (`scaffolds/tap/` dans
[muvon/octomind-tap](https://github.com/muvon/octomind-tap)). Génère le modèle, le valide, lance `git init` et
enregistre le répertoire comme tap local ; l’agent de départ est aussitôt exécutable.

| Argument | Description |
|----------|-------------|
| `TAP` | Identifiant du nouveau tap (format `user/repo`). |
| `--agent NAME` | Nom de l’agent de départ : minuscules, chiffres et traits d’union, pas de `:`. Écrit dans `agents/<name>/default.toml`. Vaut par défaut le nom du dépôt. |
| `--dir DIR` | Répertoire de destination. Vaut par défaut `./octomind-<repo>`. |

**Exemples :**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

La destination doit être absente ou être un répertoire vide. La génération échoue s’il reste un marqueur de gabarit non résolu ou si la
commande de validation déclarée par le squelette installé échoue.

## `octomind untap <TAP>`

Retirer un tap ajouté auparavant. `TAP` est obligatoire ; utilisez un identifiant listé par `octomind tap`.

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

Afficher toutes les variables d’espaces réservés et leurs valeurs actuelles.

| Option | Courte | Description |
|------|-------|-------------|
| `--preview` | `-p` | Afficher un court aperçu (3 lignes au plus) de chaque valeur |
| `--expand` | `-e` | Afficher les valeurs complètes des espaces réservés |

Sans option, `vars` tourne en mode **liste** (noms et descriptions). Vous ne pouvez pas combiner `--preview` et `--expand`.

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

Affiche l’ensemble d’espaces réservés que rapporte `octomind vars` : `{{DATE}}`, `{{SHELL}}`, `{{OS}}`, `{{BINARIES}}`, `{{CWD}}`,
`{{HOME}}`, `{{SYSTEM}}` (informations système complètes), `{{CONTEXT}}` (README + git status + arbre git), `{{GIT_STATUS}}`,
`{{GIT_TREE}}` et `{{README}}`. (`{{ROLE}}` est remplacé dans les prompts de rôles mais ne fait **pas** partie des valeurs que liste
`vars`.)

## `octomind send`

Injecter un message dans une session nommée en cours.

Fonctionne avec toute session en cours qui a démarré son écouteur d’injection (en général une session lancée avec `--daemon`,
mais pas seulement). Le message atteint la session par un transport propre au système :

- **Unix :** un socket de domaine Unix à `<run_dir>/<stem>.sock` (les noms longs sont raccourcis et suffixés d’un préfixe SHA-256 de huit chiffres) (le répertoire d’exécution est `$XDG_RUNTIME_DIR/octomind/`, ou `<system tmp>/octomind-<uid>/` quand la variable n’est pas définie).
- **Windows :** un pipe nommé `\\.\pipe\octomind-<name>`.

La session répond `ok` en cas de livraison réussie ; toute autre réponse est traitée comme une erreur et signalée.

| Option | Courte | Description |
|------|-------|-------------|
| `--name NAME` | `-n` | Nom de la session en cours à qui envoyer (obligatoire) |
| `MESSAGE` | | Texte du message. Omis, il est lu sur stdin. |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

Lancer un workflow à plusieurs étapes défini dans un fichier TOML.

| Option | Courte | Description |
|------|-------|-------------|
| `NAME|FILE` | | Nom de workflow de tap ou chemin TOML local. Omettez-le pour lister les workflows de taps disponibles. |
| `--dry-run` | | Valider et afficher le plan d’exécution sans lancer d’étape |
| `--format <FORMAT>` | | `plain` ou `jsonl` seulement ; les autres valeurs sont refusées. `jsonl` diffuse sur stdout un événement `assistant` par étape puis un événement `cost` agrégé final |

Lancer un workflow lit la saisie sur stdin ; lister les workflows et `--dry-run` ne le font pas. Les workflows de taps publics ne peuvent référencer
que des rôles de taps publics ; les fichiers locaux n’ont pas cette restriction. Les réponses d’assistant par étape, la progression, le coût
et les statistiques de tokens sont écrits sur **stderr**. À l’exécution d’une cible, **stdout** ne reçoit de sortie que pour `--dry-run` (le plan
d’exécution) ou `jsonl`. La liste sans cible s’affiche aussi sur stdout. Avec `--format jsonl`, stdout diffuse une ligne
`{"type":"assistant","content":...,"step":"<name>","session_id":""}` **à la fin de chaque étape** (le résultat final
est simplement le dernier), suivie d’une ligne `{"type":"cost",...}` avec les tokens et coûts agrégés. Ce sont les mêmes formes d’événements
qu’émet `octomind run --format jsonl`, avec un champ `step` en plus qui identifie l’étape d’origine (omis dans la
sortie de `run`). Les workflows n’ont pas de session unique pouvant être reprise, `session_id` est donc vide. Voir
[Workflows](../usage/09-workflows.fr.md).

Créez `myflow.toml` dans votre répertoire de travail avec cette définition exécutable à une étape :

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

Générer des scripts de complétion shell.

| Argument | Description |
|----------|-------------|
| `SHELL` | Shell cible : `bash`, `zsh`, `fish`, `powershell`, `elvish` |

| Shell | Commande |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

Créez le répertoire de destination avant de rediriger la sortie. Pour Zsh :

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

Ajoutez `~/.zfunc` au `fpath` de Zsh avant `compinit` dans la configuration de votre shell.

Les scripts **bash**, **zsh**, **fish** et **PowerShell** complètent les tags d’agents et les noms de rôles pour `octomind run <TAB>`, les workflows de taps pour
`octomind workflow <TAB>` et les taps installés pour `octomind untap <TAB>`. Ils obtiennent les noms par la commande cachée
`complete`. Le script Elvish ne complète pas ces noms.

## Commandes internes cachées

L’aide normale ne les liste pas, mais vous pouvez toujours les appeler. Octomind et votre shell les exécutent pour vous. `complete` lit
les données de taps en cache ; une sous-commande inconnue n’affiche rien.

| Commande / argument | Obligatoire / défaut | Signification |
|---|---|---|
| `complete SUBCOMMAND` | Obligatoire | `run` liste les tags d’agents et les rôles configurés ; `workflow` liste les workflows publics ; `untap` liste les taps installés. |
| `compact --fold PATH --session-file PATH` | Les deux obligatoires | Un `run` en mode unique la lance à sa sortie pour terminer en arrière-plan une compression en attente. |
| `engine-tools` | Aucun argument ; seulement dans les builds avec `server` | Un moteur externe la lance pour accéder aux outils de sa session. |
| `acp --copy` | Désactivé | Posé par une session qui démarre une copie d’elle-même ; la copie ne peut pas démarrer d’autres copies. |
| `acp --bound-tap` | Désactivé ; exige `TAG` et `--name` | Posé par une exécution de tap pour charger exactement le manifeste épinglé à cette exécution. |

```bash
octomind complete run
octomind complete workflow
```

## Bac à sable

Quand il est activé, le bac à sable restreint les écritures avec Landlock sous Linux ou Seatbelt sous macOS, en gardant les exceptions
d’état et temporaires définies par chaque backend. Il est actif si le réglage de configuration `sandbox` **ou** l’option `--sandbox`
est défini, et ne s’applique qu’à `run`, `server` et `acp` ; toutes les autres sous-commandes ignorent les deux. Les autres plateformes journalisent que
le bac à sable n’est pas pris en charge.

```bash
octomind run developer --sandbox
```

## Codes de sortie

| Code | Signification |
|------|---------|
| `0` | Réussite. |
| `1` | La commande a échoué ; l’erreur est affichée sur stderr. Un `run` sans démon sort aussi avec `1` quand un appel au fournisseur échoue. |
| `2` | Arguments de ligne de commande invalides (signalés par l’analyseur avant toute exécution). |
| `75` | Un `run` non interactif s’est arrêté à un seuil de dépense (`max_request_spending_threshold` ou `max_session_spending_threshold`). stderr se termine par `Stopped: request spending threshold reached` ou `Stopped: session spending threshold reached`. La session est enregistrée, l’exécution peut donc être reprise (`EX_TEMPFAIL`). |
| `130` | Une session `run` a été arrêtée de force : un second Ctrl+C, ou SIGTERM sous Unix. Le premier Ctrl+C annule seulement l’opération en cours. Un `server` quitte aussi avec `130` si une seconde demande d’arrêt écourte son extinction. |

Dans un TTY interactif, un seuil de dépense de session demande `Do you want to continue? (y/N)` au lieu d’arrêter le
processus avec `75`.

## Questions fréquentes

- **Pourquoi `--format` refuse-t-il de démarrer ?** Passez un prompt non vide par un pipe ; un stdin redirigé vide échoue aussi en mode démon.
- **Pourquoi `--resume` seul échoue-t-il dans un script ?** Donnez un nom de session ; le sélecteur exige un TTY interactif.
- **Pourquoi `send` échoue-t-il ?** La session destinataire doit toujours tourner avec son écouteur d’injection actif. Une session
  seulement enregistrée ne peut pas recevoir de messages.
- **Pourquoi un hook échoue-t-il ?** Les noms de `--hook` doivent exister dans `[[hooks]]` ; voir
  [Démon et hooks](../integration/03-daemon-and-hooks.fr.md) pour une configuration de hook complète.

## Aide et version

| Option | Courte | Description |
|------|-------|-------------|
| `--help` | `-h` | Aide racine ou de sous-commande. |
| `--version` | `-V` | Option de version à la racine ; non héritée par les sous-commandes. |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## Carte des sources

Enregistrement de la CLI : [main.rs](../../src/main.rs). Structures d’arguments et comportement : [run.rs](../../src/commands/run.rs),
[config.rs](../../src/commands/config.rs), [server.rs](../../src/commands/server.rs),
[acp.rs](../../src/commands/acp.rs), [tap.rs](../../src/commands/tap.rs), [untap.rs](../../src/commands/untap.rs),
[login.rs](../../src/commands/login.rs), [send.rs](../../src/commands/send.rs),
[vars.rs](../../src/commands/vars.rs),
[workflow.rs](../../src/commands/workflow.rs), [complete.rs](../../src/commands/complete.rs). Schéma des fichiers de workflow : [schema.rs](../../src/workflow/schema.rs).
Chemins d’état : [directories.rs](../../src/directories.rs).

## Voir aussi

- [Commandes de session](02-session-commands.fr.md)
- [Référence de configuration](03-config-reference.fr.md)
- [Variables d’environnement](04-environment-variables.fr.md)
- [Workflows](../usage/09-workflows.fr.md)
