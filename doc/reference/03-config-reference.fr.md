# Référence de configuration : champs TOML et valeurs par défaut d’Octomind

Modifiez la configuration TOML d’Octomind ou diagnostiquez une erreur de chargement avec cette référence : chaque champ et sa valeur par
défaut. Elle couvre le modèle livré complet, les champs analysés optionnels et les réglages de modèle, de rôle, d’outil et de plugin.

## Pour commencer

```bash
octomind config
octomind config --show
octomind config --validate
```

Le chemin par défaut est `~/.local/share/octomind/config/config.toml` sous macOS/Linux et
`%LOCALAPPDATA%\octomind\config\config.toml` sous Windows. Voir [Variables d’environnement](04-environment-variables.fr.md) pour les
surcharges de chemins et d’identifiants. `--show` affiche des réglages choisis, pas un vidage TOML complet. Le démarrage peut créer ou
migrer la configuration même pour des commandes d’inspection. Utilisez [default.toml](../../config-templates/default.toml) comme
fichier de départ complet.

Les tables ci-dessous suivent l’ordre du modèle. « Défaut » signifie la valeur livrée dans ce modèle, pas la permission d’omettre une
clé obligatoire. Les exemples sont des fragments à fusionner dans ce fichier complet ; remplacez une table existante au lieu de la déclarer
deux fois. Les tableaux d’entrées nommées exigent un remplacement complet quand on redéfinit un nom.

## Configuration en plusieurs fichiers

Octomind gère une configuration répartie en fichiers. Tous les fichiers `*.toml` du répertoire de configuration sont fusionnés :

1. `config.toml` est chargé en premier
2. Les autres fichiers `*.toml` sont chargés par ordre alphabétique
3. Les tables fusionnent en profondeur ; les tableaux de tables se concatènent ; les tableaux scalaires comme `allowed_tools` sont remplacés
4. Les entrées de tableau de même `name` sont dédoublonnées (la dernière entrée gagne en entier ; ce n’est pas une retouche champ par champ)
5. Les valeurs scalaires sont remplacées par les fichiers ultérieurs

Cela permet d’organiser la configuration par sujet (par exemple `mcp-github.toml`, `commands-custom.toml`).

**Cas particulier : les fichiers de surcharge `mcp-*.toml`**

Les fichiers correspondant au motif `mcp-*.toml` sont chargés **APRÈS** tous les autres fichiers `*.toml`, quelle que soit leur
position alphabétique. Ils peuvent ainsi remplacer de façon fiable les serveurs MCP de même nom définis dans des fichiers antérieurs comme `mcp.toml`.

Sans ce traitement spécial, `mcp.toml` se classerait après `mcp-github.toml` et écraserait en silence
les surcharges de serveurs.

Ce mécanisme sert à l’action `persist` de l’outil `mcp` appelable par le modèle, qui écrit dans
`<config_dir>/mcp-<name>.toml` avec `auto_bind = ["<role>"]` quand le serveur est activé. Persister un serveur désactivé omet `auto_bind` ;
il reste défini mais n’est pas activé automatiquement au démarrage suivant.

Le `OCTOMIND_CONFIG_PATH` choisi détermine le répertoire à fusionner et le chemin principal de migration et d’enregistrement ; il ne
limite pas le chargement à un fichier. Le fichier littéralement nommé `config.toml` reste trié en premier. Les modifications ordinaires s’enregistrent au
chemin chargé ; `config --upgrade` et les chemins affichés utilisent le `<data>/config/config.toml` standard. S’il n’existe aucun TOML,
le chargement crée la configuration intégrée par défaut. Les fichiers existants doivent fournir ensemble les champs obligatoires ; ils ne sont
pas automatiquement superposés au modèle.

Pour une configuration répartie, placez ce qui suit dans `model-local.toml` à côté de `config.toml` :

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Réglages à la racine

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `version` | u32 | `41` | Version de la configuration. Ne pas modifier. Sert aux mises à niveau automatiques. |
| `log_level` | chaîne | `"info"` | Verbosité de la journalisation : `"none"`, `"info"`, `"debug"` |
| `default` | chaîne | `"assistant"` | Agent par défaut pour un `run`, `acp` ou `server` sans argument. Voir la note ci-dessous. |
| `sandbox` | bool | `false` | Restreint les écritures pour `run`, `acp` et `server` ; ces commandes acceptent aussi `--sandbox`. |
| `telemetry` | bool | `true` | Télémétrie d’utilisation, anonyme sauf si vous êtes connecté au hub Octomind. Remplacée à l’exécution par `OCTOMIND_TELEMETRY`, et par `DO_NOT_TRACK=1` avant l’une et l’autre. Voir [Télémétrie](04-environment-variables.fr.md#télémétrie) pour la liste exacte des champs. |
| `commit_attribution` | chaîne | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | Ligne de fin Git que l’agent ajoute aux commits qu’il écrit, sauf avis contraire de l’utilisateur sur l’attribution. `""` = aucune ligne et aucune instruction dans le prompt système. |

> **À propos de la valeur de `default` :** `"assistant"` est un **agent de tap** livré par le tap intégré par défaut `muvon/tap` (qui se résout vers le dépôt GitHub `github.com/muvon/octomind-tap`), *pas* un rôle défini dans ce fichier. C’est l’assistant global. Un nom est d’abord recherché parmi vos `[[roles]]` locaux, un rôle local du même nom qu’un agent de tap a donc priorité ; sinon il démarre l’agent de tap de ce nom. La valeur est un tag : `<namespace>` pour l’agent de base d’un espace de noms, ou `<namespace>:<variant>` pour une variante d’un tap privé ; `<namespace>:default` est l’agent de base.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## Performances et limites

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | Limite stricte des tokens de réponse MCP. Les réponses sont tronquées au-delà. C’est aussi le budget partagé par prompt des ressources textuelles intégrées et liens de fichiers d’ACP. `0` = illimité. |
| `max_session_tokens_threshold` | usize | `300000` | Limite de sécurité sur le contexte complet, en plus plafonnée par la fenêtre du modèle moins la réserve de sortie. `0` retire cette limite configurée, pas le plafond du modèle. Maximum `2,000,000` ; un dépassement irrécupérable donne une erreur avant la requête au fournisseur. |
| `cache_keepalive_enabled` | bool | `false` | Garder le cache de prompt chaud avec des pings pendant que la session attend une réponse ou une longue exécution d’outil. L’intervalle vaut 0,9 × le TTL du marqueur de cache le plus récent (270 s pour le cache de conversation de 5 min). Chaque ping est un préchauffage de cache (`max_tokens: 0`, lecture de cache seulement, aucune sortie). Le nombre de pings par attente est calculé d’après le prix du modèle et les attentes propres à la session (réponses, travail en arrière-plan et exécutions d’outils apprises séparément), borné par `(cache_write − cache_read) / cache_read × tail share` pings, par deux pings tant que trois attentes d’un genre n’ont pas été mesurées, et par la plus longue attente de ce genre observée ; un réveil planifié connu est couvert quand c’est abordable. Aucun ping n’est envoyé quand la requête suivante compresse ou élague la conversation de toute façon, et un ping qui manque le cache ou est limité en débit arrête le maintien. `/info` indique les pings envoyés, leur coût et le dernier budget. Seuls les fournisseurs avec une politique de maintien reçoivent des pings ; via `octohub:` (>= 0.16.3), le hub ne préchauffe que la voie qui a servi la conversation, quand son fournisseur a une politique. |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## Interface utilisateur

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | Mettre en forme les réponses de l’IA avec le rendu markdown. |
| `markdown_theme` | chaîne | `"default"` | Thème : `"default"`, `"dark"`, `"light"`, `"ocean"`, `"solarized"`, `"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | USD dépensés depuis le dernier point de contrôle accepté ; la CLI interactive demande s’il faut continuer, les pipes, ACP et WebSocket refusent. `0.0` = sans limite. |
| `max_request_spending_threshold` | f64 | `0.0` | Limite de dépense par requête. Arrête l’exécution au dépassement. `0.0` = sans limite. |
| `max_identical_rounds` | usize | `10` | Arrêt net des boucles d’outils emballées : quand ce nombre de tours d’outils d’affilée répètent des appels et des résultats déjà vus depuis le dernier résultat nouveau (le tour précédent à nouveau, ou un cycle sur quelques-uns), le tour se termine par un avis au lieu d’une autre requête au modèle. `0` = désactivé. Obligatoire dans le fichier ; la mise à niveau vers la version 32 l’ajoute avec la valeur de l’ancien `supervisor.max_identical_rounds`. |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## Activation automatique des capacités

| Champ | Type | Défaut | Description |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | Activer automatiquement des capacités sur les messages utilisateur. Désactivez pour exiger des appels manuels `capability(action="enable")`. |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

Un plugin est un programme séparé qui participe à la boucle de l’agent. Octomind lui envoie un événement à des points fixes (début de
session, chaque prompt, avant et après les appels d’outils, fin d’un tour, etc.) et applique les effets qu’il renvoie.
La liste est optionnelle ; une liste absente ou vide signifie une simple boucle d’agent. Voir [Plugins](../usage/14-supervisor.fr.md)
pour la façon dont octomind les démarre et les surveille.

Le `config-templates/default.toml` livré a `plugins = []`. Une **nouvelle** configuration, créée à la première exécution ou par
`octomind config`, liste une entrée, Besydr (un tableau en ligne, car les clés racine doivent précéder le premier en-tête de table) :

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

Si `besydr` n’est pas installé, octomind le télécharge à la première utilisation depuis la version signée que nomme l’entrée et ne
le met jamais à jour de lui-même. Pour vous en passer, mettez `enabled = false` sur l’entrée ou retirez-la. Les entrées peuvent aussi
s’écrire en tables `[[plugins]]`, par exemple dans un fichier de configuration réparti.

| Champ | Type | Défaut | Description |
|---|---|---|---|
| `name` | chaîne | obligatoire | Nom unique, utilisé dans les avis et les journaux. Un nom en double est une erreur de validation. |
| `type` | énumération | obligatoire | `"stdio"` (octomind démarre le programme et parle par son entrée et sa sortie standard), `"socket"` (un socket Unix local ; non géré sous Windows) ou `"http"` (octomind envoie chaque message en POST sur une URL). |
| `command` | chaîne | absent | Programme à démarrer. Obligatoire pour `stdio` ; pour `socket`, démarré seulement quand rien ne répond sur `path`. |
| `args` | tableau de chaînes | `[]` | Arguments de `command`. |
| `path` | chaîne | absent | Chemin du socket. Obligatoire pour `socket`. |
| `url` | chaîne | absent | Point de terminaison commençant par `http://` ou `https://`. Obligatoire pour `http`. |
| `headers` | table de chaînes | `{}` | En-têtes de requête supplémentaires pour `http`. Les valeurs acceptent `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | Mettez `false` pour garder l’entrée sans démarrer le plugin. |
| `roles` | tableau de chaînes | `[]` | Rôles auxquels le plugin s’applique ; vide signifie tous. Une entrée correspond exactement au tag de l’agent en cours, ou nomme son espace de noms, `developer` couvre donc aussi `developer:acme`. |
| `timeout_seconds` | u64 | absent | Limite haute en secondes du temps qu’octomind attend la réponse à un événement sans nouvelles du plugin, de `1` à `3600`. Un plugin déclare ce temps par événement (30 secondes pour un événement non déclaré et pour la négociation) ; avec ce champ, la plus petite valeur s’applique. |
| `install_manifest` | chaîne | absent | URL `https://` d’un manifeste de version signé. Quand `command` n’est pas installé, octomind télécharge depuis lui le programme de la machine. Seulement pour `stdio` et `socket` ; exige `command` et `install_key`. |
| `install_key` | chaîne | absent | Clé publique Ed25519 (base64 de 32 octets) avec laquelle le manifeste doit être signé. Exige `install_manifest` ; chacun est invalide sans l’autre. |

Les clés inconnues d’une entrée sont refusées. Quand un plugin ne peut pas démarrer ou ne répond pas, octomind continue sans lui
et affiche un avis. Après 3 événements échoués ou sans réponse d’affilée, il met le plugin en pause 30 secondes puis réessaie.
Chaque essai raté double la pause, jusqu’à 10 minutes (voir
[Échecs](../integration/05-plugins.fr.md#échecs)). Les réglages propres à Besydr sont dans son fichier de configuration, pas ici : voir
[la configuration de Besydr](https://besydr.com/docs/configuration).

## `[model]`

Le profil complet du modèle principal et la base d’héritage. Les profils persistants de rôle et de compression utilisent les
mêmes champs ; les surcharges par nom seul de tap ou de workflow conservent les paramètres hérités.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `name` | chaîne | `"octohub:auto"` | Identifiant de modèle qualifié par le fournisseur |
| `reasoning_effort` | énumération | `"medium"` | `"none"`, `"low"`, `"medium"`, `"high"`, `"xhigh"` ou `"max"`. `"none"` ne demande aucun raisonnement et coupe la réflexion là où le fournisseur a un interrupteur (Alibaba, DeepSeek, Z.AI, OpenRouter, OpenAI) ; c’est le défaut de `[compression.model]`, dont la sortie est un résumé, pas une décision |
| `max_tokens` | u32 | `32768` | Tokens de sortie maximum ; `0` suit le comportement du fournisseur |
| `max_retries` | u32 | `1` | Nouvelles tentatives auprès du fournisseur |
| `retry_timeout` | u64 | `30` | Base du recul exponentiel en secondes |
| `request_timeout_seconds` | u64 | `300` | Échéance totale par tentative de requête HTTP/WebSocket ; `0` la désactive |
| `stream_timeout_seconds` | u64 | `0` | Limite d’inactivité des réponses SSE/WebSocket ; `0` la désactive ; n’allonge jamais l’échéance totale |
| `request_transport` | énumération | `"websocket"` | `"websocket"` ou `"http"`. S’applique aux seuls modèles `octohub:` et `chatgpt:` ; les autres fournisseurs l’ignorent. Obligatoire dans le fichier ; la migration v26 l’ajoute avec la valeur `"websocket"` |

`request_transport` s’applique à chaque appel de modèle `octohub:` et `chatgpt:`, y compris les appels de
compression qui en héritent. Mettez `request_transport = "http"` pour désactiver ce mode. Les erreurs WebSocket ne basculent pas en silence vers
HTTP et ne rejouent pas une requête. La bibliothèque déduit l’URL WebSocket d’Octohub de l’URL HTTP(S) de base existante,
en préservant les hôtes et ports privés ; aucun réglage de point de terminaison distinct n’est nécessaire.

Appels WebSocket de ChatGPT : chaque événement de réponse ou ping/pong reçu réinitialise le minuteur d’inactivité ; l’attente d’une
connexion de session ne le consomme pas. L’établissement de la connexion a une échéance distincte.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

Table du nom de capacité vers la surcharge de fournisseur. Les agents de tap l’utilisent pour router certaines capacités vers d’autres fournisseurs.

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

Type : table de chaînes vers chaînes ; défaut `{}`. Chaque clé correspond à un fichier TOML de fournisseur dans le répertoire `capabilities/` du
tap.

## `[taps]`

Table chaîne vers chaîne, par défaut `{}`, du tag d’agent de tap vers un nom de modèle. Une clé est un tag (`"acme:reviewer"`) ou un espace de noms
(`"acme"`, l’agent de base et toute variante sans clé propre) ; un tag exact l’emporte sur son espace de noms. Elle ne change
que `name` ; tous les autres paramètres viennent du profil principal avant toute surcharge indépendante du rôle.

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**Priorité (la plus haute gagne) :** surcharge explicite à l’exécution > le `[roles.model]` du rôle actif > la correspondance de nom de tap >
`[model]`.

1. L’option `--model` de la CLI (si fournie)
2. Le `model` que déclare le rôle ou manifeste de l’agent (pour `developer`, le modèle de rôle du manifeste)
3. Le profil `[model]` principal, dont le `name` est remplacé par la correspondance de tap quand elle existe

`[taps]` ne s’applique qu’aux agents de tap. Les rôles simples résolvent directement `[roles.model]` contre `[model]`.

## `[[roles]]`

Définir des rôles personnalisés qui remplacent ou étendent les agents fournis par les taps.

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `name` | chaîne | oui | Identifiant du rôle (par exemple `"developer"`, `"assistant"`) |
| `system` | chaîne | oui | Prompt système. Accepte les variables de modèle. |
| `welcome` | chaîne | oui | Message de bienvenue au début de la session. Accepte les variables de modèle ; utilisez `""` pour aucune bannière. |

Les entrées de rôles livrées sont ci-dessous ; les chaînes `system` complètes sont dans le modèle lié. Aucune de ces trois
entrées ne déclare de surcharge de modèle. `system` et `welcome` sont des chaînes obligatoires, sans défaut générique pour un nouveau rôle.

| Nom | But du système par défaut / bienvenue | `server_refs` par défaut | `allowed_tools` par défaut |
|---|---|---|---|
| `task_refiner` | Affiner la vraie demande de l’utilisateur ; bienvenue `""`. | `[]` | `[]` |
| `task_researcher` | Rassembler un contexte ciblé ; bienvenue `""`. | `["filesystem"]` | `["view"]` |
| `reduce` | Conserver l’historique d’architecture ; bienvenue `""`. | `[]` | `[]` |

### `[roles.model]`

Profil de modèle partiel optionnel du rôle. Chaque champ omis hérite de sa valeur de `[model]`. L’exemple ci-dessous
ne change que le nom et l’effort.

### `[roles.mcp]`

Configuration MCP du rôle. Omettre toute la table donne des listes vides ; si la table est présente, les deux listes sont
obligatoires. Les valeurs livrées varient selon le rôle, comme ci-dessus.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | Noms des serveurs MCP à activer pour ce rôle |
| `allowed_tools` | string[] | `[]` | Motifs d’accès aux outils. Vide = tous. Accepte les jokers : `"core:*"`, `"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

Configuration MCP (Model Context Protocol) globale.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | Limite externe des outils pour chaque rôle et chaque serveur que vous activez pendant une session ; un serveur sans outil autorisé ne démarre jamais. Vide = aucune limite. |
| `code_mode` | bool | `true` | Activé : les outils MCP externes (stdio/http) ne sont pas envoyés au modèle comme définitions d’outils ; l’outil intégré `code` les liste par signature et le modèle les appelle depuis des scripts, dans chaque session quelles que soient les autorisations accordées au rôle. Désactivé : chaque outil est envoyé comme définition et il n’y a pas d’outil `code`. |
| `async_yield_seconds` | entier | `0` | Combien de secondes un appel à un serveur MCP, un outil de projet ou `code` peut durer avant que son tour reçoive une réponse sans lui. L’appel continue comme job de la session et son résultat atteint le modèle à la fin. `0` = désactivé : un appel retient son tour jusqu’à son retour, et une tâche serveur que renvoie l’appel d’une session tourne de toute façon en job d’arrière-plan. Voir [Appels d’outils de longue durée](../usage/07-mcp-tools.fr.md#appels-doutils-de-longue-durée). |
| `async_max_wait_seconds` | entier | `600` | La plus longue durée, en secondes (1 à 86400), qu’un appel `wait` retient pour le résultat d’un appel en cours. Lu seulement quand `async_yield_seconds` n’est pas `0`. |

### `[[mcp.servers]]`

Définitions des serveurs MCP. Trois types pris en charge : `builtin`, `http`, `stdio`.

**Serveurs intégrés** (déclarés dans le modèle ; activés par des références de rôle ou un `auto_bind` exact, sans processus
externe) :

| Serveur | Outils | Description |
|--------|-------|-------------|
| `core` | `recall` (quand l’attention ou la gouvernance est activée) | Récupération de la mémoire de session ; la gouvernance est activée par défaut |
| `orchestration` | `tap`, `schedule`, `monitor` | Délégation, messages planifiés et surveillance de flux d’événements |
| `runtime` | `mcp`, `skill`, `capability` | Changer de serveurs, de compétences et de capacités pendant une session |

> **`filesystem` n’est pas déclaré ici.** C’est un serveur `stdio` externe adossé à octofs et fourni par les capacités des taps. La disponibilité des outils vient du serveur externe installé. `/mcp full` montre les schémas de référence du serveur installé.

### Champs communs des serveurs

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `name` | chaîne | oui | Identifiant unique du serveur |
| `type` | chaîne | oui | `"builtin"`, `"http"` ou `"stdio"` |
| `timeout_seconds` | u64 | oui | Délai par opération ; la progression d’un appel d’outil réinitialise cette échéance d’inactivité, suspendue pendant que l’utilisateur répond à une élicitation MCP (modèle : 30) |
| `tools` | string[] | oui | Filtre d’outils. Vide = tous. Accepte les jokers comme `"github_*"`. |
| `auto_bind` | string[] | non ; absent | Noms exacts des rôles pour lesquels inclure automatiquement ce serveur. |

### Champs des serveurs HTTP

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `url` | chaîne | oui | URL du point de terminaison du serveur |
| `headers` | table de chaînes | non ; `{}` | En-têtes envoyés à chaque requête. Les valeurs acceptent `{{ENV:KEY}}`. Un en-tête `Authorization` configuré désactive la découverte OAuth. |

> **Authentification :** configurez un en-tête `Authorization` statique pour des bearer tokens ou clés d’API. Sans lui, Octomind utilise la découverte d’autorisation MCP (RFC 9728), s’enregistre par CIMD/DCR et s’authentifie avec PKCE.

### Champs des serveurs stdio

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `command` | chaîne | oui | Exécutable à lancer |
| `args` | string[] | oui | Arguments de la commande ; utilisez `[]` s’il n’y en a pas |
| `env` | table de chaînes | non ; `{}` | Entrées d’environnement du processus enfant ; les valeurs acceptent `{{ENV:KEY}}` |
| `cwd` | chaîne | non ; absent | Répertoire de travail de l’enfant ; omis, il hérite de celui d’Octomind (les plugins peuvent définir leur racine) |

Le modèle déclare `core`, `runtime` et `orchestration`, chacun avec `type = "builtin"`, `timeout_seconds =
30` et `tools = []`. Les entrées HTTP/stdio sont des exemples commentés, pas des défauts actifs. Les délais doivent être de 1 à 3600 secondes.
Les serveurs liés automatiquement gagnent aussi des `server_refs` et, en cas de restriction, une autorisation `server:*` dans le rôle fusionné. Les exécutables
de `.agents/tools/` deviennent aussi des outils ; vous ne déclarez pas de serveur pour eux.

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

L’exemple HTTP exige votre point de terminaison en marche et `MY_MCP_TOKEN` ; l’exemple stdio exige `octofs` installé. Examinez la
surface réellement activée dans une session :

```text
/mcp full
```

## `[[hooks]]`

Écouteurs HTTP de webhooks qui font passer les charges par des scripts et injectent la sortie dans des sessions.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `name` | chaîne | obligatoire | Identifiant unique du hook |
| `bind` | chaîne | obligatoire | Adresse du serveur HTTP (par exemple `"0.0.0.0:9876"`) |
| `script` | chaîne | obligatoire | Chemin d’un script exécutable |
| `timeout` | u64 | `30` | Délai du script en secondes (1-3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

Aucun hook n’est actif dans le modèle. Pour essayer l’exemple, créez son script, ajoutez le TOML ci-dessus, puis lancez et envoyez une
charge (la dernière commande va dans un autre terminal) :

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

Commandes de session personnalisées déclenchées par `/run <name>`. Chaque entrée délègue à un rôle par ACP : le modèle réel, le prompt
système et la configuration MCP vivent dans `[[roles]]`, pas ici. `name` est le mot que vous tapez après `/run`. Voir la table des champs
ci-dessous, avec les champs obligatoires `input_mode` / `output_mode` / `output_role`.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

Le modèle ne livre que la commande `reduce` ci-dessus. Lancez-la dans une session existante :

```text
/run reduce
```

> Les **workflows d’IA à plusieurs étapes** ne se définissent plus dans cette configuration. Utilisez la CLI externe : `octomind workflow <file.toml>` ; voir [doc/usage/09-workflows.md](../usage/09-workflows.fr.md).

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `name` | chaîne | obligatoire | Nom de la commande, tapé après `/run` |
| `description` | chaîne | obligatoire | Description lisible (utilisée dans l’aide, MCP) |
| `command` | chaîne | obligatoire | Commande ACP à exécuter : `"octomind acp <role_name>"` (servie dans le processus de la session), ou un autre programme qui parle ACP par stdio (démarré en processus enfant) |
| `workdir` | chaîne | `"."` | Répertoire de travail (relatif au workdir de la session). Le seul champ optionnel. |
| `input_mode` | chaîne | **obligatoire** | Comment la saisie est fournie : `"last"`, `"all"`, `"summary"` |
| `output_mode` | chaîne | **obligatoire** | Comment la sortie agit sur la session : `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | chaîne | **obligatoire** | Rôle des messages de sortie : `"assistant"`, `"user"` |

> `input_mode`, `output_mode` et `output_role` n’ont **pas de défaut** : le chargement de la configuration échoue si l’un est omis. Seul `workdir` est optionnel.

## Migration des anciens agents

La version 36 retire l’exemple `[[agents]]` d’origine. Les commandes ACP personnalisées et les retours d’outils synchrones n’ont
pas d’équivalent automatique : préservez leur commande et leur workdir, migrez leurs appelants, puis retirez les entrées.
Aucune permission de tap n’est ajoutée automatiquement. Pour la délégation par rôles, voir [rôles de tap](../use-cases/05-multi-agent-delegation.fr.md).

## `[[prompts]]`

Modèles de prompts réutilisables accessibles par `/prompt <name>`.

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `name` | chaîne | oui | Identifiant du prompt |
| `description` | chaîne | non | Texte optionnel affiché dans la liste de `/prompt` |
| `prompt` | chaîne | oui | Texte de prompt injecté dans la session |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

Le modèle livre `review`, `explain`, `optimize`, `test` et `debug`, chacun avec sa description et son texte de prompt
dans [default.toml](../../config-templates/default.toml). Il n’y a pas de défaut générique pour `name` ou `prompt` ;
`description` est absente si elle est omise. Le texte est injecté tel quel, sans substitution de variables.

```text
/prompt review
```

## `[skills]`

Activation et validation automatiques des compétences.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | Activer l’activation déclarative par règles (vérifiée à chaque message utilisateur) |
| `activation_advice` | bool | `true` | Suggérer les compétences pertinentes quand aucune ne s’est activée et que le modèle peut utiliser l’outil `skill` |
| `auto_validation` | bool | `false` | Activer l’exécution des scripts validate à la fin des tours de l’assistant |
| `activation_timeout` | u64 | `3` | Réservé. Les règles sont évaluées dans le processus (aucun délai nécessaire) |
| `validation_timeout` | u64 | `60` | Secondes par script validate. `0` = illimité |
| `max_retries` | u32 | `3` | Nombre maximal de nouvelles validations par compétence avant abandon |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **Portée de `auto_validation` :** ce drapeau ne contrôle que les scripts `validate` déclarés dans les fichiers `SKILL.md`. Il ne contrôle **pas** le système distinct de garde-fous `[[validator]]` de `.agents/guardrails.toml` : ces validateurs de fin de tour tournent sans condition, quel que soit ce réglage.

## `[timing]`

Calibration par personne de l’estimation du temps humain et de l’énergie dans `/report`. Les défauts sont des hypothèses de départ ; voir
[Temps humain et énergie](../usage/05-sessions.fr.md#temps-humain-et-énergie) pour le modèle, ses sources et la procédure
de calibration. Les vitesses de lecture, de revue et de frappe et les seuils des avertissements sont des valeurs de recherche fixées dans
[timing.rs](../../src/session/timing.rs), pas dans la configuration.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | Temps de réflexion ajouté à l’estimation lecture + frappe de chaque tour, en minutes |
| `deliberation_factor` | f64 | `2.0` | Plafond du temps actif avant une saisie, en multiple de l’estimation du tour |
| `attention_window_min` | f64 | `30.0` | Minutes après votre dernière saisie pendant lesquelles une exécution d’agent compte du temps d’attente |
| `review_weight` | f64 | `2.0` | Énergie par minute de lecture de code, rapportée au dialogue, à la rédaction de spécifications et aux vérifications de comportement (poids 1) |
| `wait_weight` | f64 | `0.25` | Énergie par minute d’attente attentive |
| `switch_cost_dhe` | f64 | `0.05` | Coût en énergie d’une bascule entre sessions parallèles, en DHE |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

Les configurations antérieures à la version de schéma 20 gagnent cette section à la mise à niveau ; les valeurs déjà présentes sont conservées.

## `[compression]`

Système de compression automatique du contexte.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | Nombre maximal d’entrées de connaissances critiques conservées d’une compression à l’autre |
| `analysis_findings_max_tokens` | usize | `6000` | Budget strict de tokens des résultats d’analyse conservés ; `0` désactive leur conservation |
| `threshold` | usize | `120000` | Déclencheur de base de la compression automatique en tokens ; `0` désactive les contrôles automatiques, `/done` pouvant toujours forcer la compression |
| `idle` | bool | `true` | Quand vous envoyez un message après l’expiration du cache de prompts du fournisseur, compresser d’abord si le calcul de coût indique que cela économise de l’argent |
| `plan` | bool | `true` | Après qu’un plugin confirme une tâche achevée et qu’une autre tâche du plan reste, envisager un repli anticipé sous les contrôles normaux de coût et de sécurité |

Le déclencheur s’adapte pendant un long tour : chaque compression le monte géométriquement, plafonné sous le plafond utilisable,
et votre message suivant le réinitialise. La compression peut donc attendre au-delà de `threshold`.

> **La profondeur est calculée, pas configurée.** Quand la compression devient éligible, la profondeur de chaque compression est déduite à chaque cycle du rythme mesuré de croissance de la session et du plafond de contexte : le plus bas de `max_session_tokens_threshold` (voir Performances et limites) et de la fenêtre utilisable du modèle de session. Le ratio déduit reste toujours dans [2.0, 16.0].

### `[compression.attention]`

Suivi optionnel à la manière de PACT autour de la compression : il enregistre d’où vient chaque élément de preuve et protège
l’état de la tâche en cours.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | Activer la sélection et le rendu de preuves causales étiquetées par provenance |
| `validator` | bool | `true` | Refuser les compactions optionnelles dont les unités repliées ont une attribution invalide |
| `telemetry` | bool | `true` | Conserver, à côté de l’archive sans perte, un enregistrement sans contenu de la décision de compression |

### `[compression.attention.governance]`

| Champ | Type | Défaut | Description |
|---|---|---|---|
| `enabled` | bool | `true` | Préserver autour de la compaction les épingles de tâche et la limite active gérées à l’exécution. |
| `verify_hash` | bool | `true` | Vérifier les empreintes de gouvernance avant de valider la compaction. |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Gardez les clés scalaires de `[compression]` avant les en-têtes imbriqués `[compression.attention]` et `[compression.model]` ; TOML rattache
les scalaires suivants à la table imbriquée la plus récente.

### `[compression.model]`

Modèle utilisé pour les décisions de compression et la génération des résumés.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `name` | chaîne | `"octohub:auto"` | Nom du modèle de compression |
| `reasoning_effort` | énumération | `"none"` | Surcharge de l’effort de réflexion ; la compression produit des résumés plutôt que des décisions, le défaut livré coupe donc le raisonnement là où c’est possible |
| `max_tokens` | u32 | `32000` | Tokens maximum pour la décision et le résumé |
| `max_retries` | u32 | `1` | Nouvelles tentatives |
| `retry_timeout` | u64 | `30` | Base du recul entre tentatives (secondes) |
| `request_timeout_seconds` | u64 | `300` | Échéance totale par tentative de requête HTTP/WebSocket ; `0` la désactive |
| `stream_timeout_seconds` | u64 | `0` | Limite d’inactivité des réponses SSE/WebSocket ; `0` la désactive ; n’allonge jamais l’échéance totale |
| `request_transport` | énumération | `"websocket"` | `"websocket"` ou `"http"` (octohub et chatgpt seulement) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## Champs analysés absents des réglages actifs du modèle

Octomind lit aussi les champs ci-dessous, bien que le modèle ne les définisse pas. Il remplit lui-même `role_map`,
`runtime_output_mode`, `working_directory` et `config_path` pendant l’exécution ; vous ne pouvez pas les définir en TOML.

| Chemin | Type | Comportement s’il est omis | Signification |
|---|---|---|---|
| `system` à la racine | chaîne optionnelle | Absent | Ancien prompt sérialisé ; les prompts de session viennent toujours des rôles. Mentionné seulement dans les commentaires du modèle ; placez-le avant toute table. |
| `roles.model` | profil partiel ou chaîne de modèle | Hérite du profil principal | Tous les champs de `[model]` sont acceptés ; les rôles du modèle l’omettent. |
| `mcp.servers.auto_bind` | tableau de chaînes optionnel | Pas de liaison automatique | Activation par correspondance exacte de rôle ou de tag. |
| `mcp.servers.env` (stdio) | table de chaînes | `{}` | Surcharges d’environnement de l’enfant. |
| `mcp.servers.cwd` (stdio) | chaîne optionnelle | Hérite du répertoire de travail | Répertoire du processus enfant. |
| `commands.workdir` | chaîne | `"."` | Répertoire d’exécution relatif au workdir de la session. |
| Ancien `compression.decision` | profil partiel | Utilisé seulement si `compression.model` est absent | La normalisation au chargement le transforme en `[compression.model]` ; une chaîne `model` imbriquée devient `name`. |
| Anciens champs de modèle à plat sur la racine ou un rôle | Mêmes types de paramètres que `[model]` | Comblent les trous du profil imbriqué | `reasoning_effort`, `max_tokens`, `max_retries`, `retry_timeout`, `request_timeout_seconds`, `stream_timeout_seconds`, `request_transport`. |
| `registry.cache_ttl_hours` | u64 | `24` | Intervalle de rafraîchissement des manifestes, décrit plus bas. |
| `registry.tap`, `registry.ref` | chaîne | obligatoire ; le modèle les définit | Tap intégré et sa révision à servir, décrits plus bas. |

La chaîne `model` à la racine et les anciens paramètres de modèle à plat sont des entrées de migration et de normalisation, pas le format de sortie
de la version 12 ; utilisez `[model]`. Les types de compatibilité `ProvidersConfig`/`OpenRouterConfig` de `src/config/providers.rs`
ne sont pas des champs du `Config` chargé ; ils n’activent pas le stockage d’identifiants en TOML.

`temperature`, `top_p` et `top_k` sont obsolètes depuis la version de configuration 34. Ils sont ignorés et signalés comme
obsolètes au chargement ; `octomind config --upgrade` les retire, et ils disparaîtront dans une version ultérieure.

## `[registry]`

Règle le cache des manifestes d’agents récupérés dans les taps. Les sources du registre elles-mêmes se gèrent avec `octomind tap
<user/repo> [path]` et `octomind untap <user/repo>`.

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | Durée pendant laquelle un manifeste de tap récupéré reste en cache avant d’être revérifié. |
| `tap` | chaîne | aucun ; obligatoire, le modèle met `"muvon/tap"` | Le tap intégré, au format `user/repo`. Il est toujours chargé, après les taps ajoutés avec `octomind tap`, et ne peut être ajouté ni retiré par cette commande. |
| `ref` | chaîne | aucun ; obligatoire, défini par le modèle de configuration | Branche, tag ou commit du tap intégré à servir. Les taps que vous ajoutez suivent leur branche par défaut. Octomind n’a de repli intégré pour aucune des deux clés ; la mise à niveau de la configuration les écrit. |

Les manifestes récupérés sont mis en cache à `<data>/agents/<tag>.<source>.toml`, le `:` d’un tag de variante étant écrit `_`, où `<source>` est le tap, et pour le tap intégré aussi la `ref`. Dans le TTL, le manifeste en cache est servi
immédiatement. Une fois plus ancien que le TTL, Octomind utilise toujours la copie en cache et récupère la dernière version en
arrière-plan. Voir [Système de taps](../integration/04-tap-system.fr.md) pour le comportement du registre.

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## Garde-fous (`.agents/guardrails.toml`)

Ce fichier de projet distinct est analysé par `src/config/guardrails.rs` ; aucune de ces clés n’a sa place dans la configuration principale. Chaque
table est un tableau optionnel, vide par défaut. Le guide complet et les exemples de scripts sont dans
[Garde-fous](../usage/18-guardrails.fr.md).

| Table | Clés obligatoires (chaîne) | Clés optionnelles (type ; défaut) | Signification |
|---|---|---|---|
| `[[pipe]]` | `name`, `command` | `match` (chaîne regex ; absent), `when` (`first`/`any` ; `any`), `roles` (tableau de chaînes ; `[]`) | Transformer la saisie avant le modèle. |
| `[[guard]]` | `match`, `message` | `has` (chaîne ou tableau de chaînes ; `[]`), `when` (tableau de chaînes ; `[]`) | Refuser les appels d’outils correspondants selon des conditions de capacité et d’historique. |
| `[[hook]]` | `script` | `match` (chaîne cible ; absent), `result` (chaîne regex ; absent), `on` (`success`/`error`/`any` ; `any`) | Traiter les résultats d’outils. |
| `[[validator]]` | `name`, `script` | `match` (regex sur le message final ; absent), `when` (tableau de chaînes ; `[]`), `roles` (tableau de chaînes ; `[]`) | Valider les tours de l’assistant. |

Les conditions `when` des gardes et validateurs utilisent `+target` (utilisé) ou `-target` (non utilisé). Un filtre de rôle correspond ici exactement au tag de l’agent en cours,
ou nomme son espace de noms (`developer` couvre `developer:acme`). Le `auto_bind` MCP de la configuration principale reste à correspondance exacte. Le `[[hook]]` de projet est distinct de l’écouteur HTTP
`[[hooks]]` de la configuration principale.

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## Variables de modèle

Ces variables sont remplacées dans les champs `system` et `welcome` des rôles au moment de l’expansion des prompts :

| Variable | Description |
|----------|-------------|
| `{{CWD}}` | Répertoire de travail courant |
| `{{ROLE}}` | Nom du rôle actif |
| `{{DATE}}` | Date courante |
| `{{SHELL}}` | Shell de l’utilisateur |
| `{{OS}}` | Système d’exploitation |
| `{{BINARIES}}` | Outils binaires disponibles |
| `{{GIT_STATUS}}` | État du dépôt Git |
| `{{GIT_TREE}}` | Arborescence des fichiers du projet |
| `{{README}}` | Contenu du README.md à la racine du projet |
| `{{CONTEXT}}` | Contexte du projet regroupé (README, état Git, arbre suivi) |
| `{{SYSTEM}}` | Informations système courantes (shell, système, répertoire de travail, binaires) |

> **`{{HOME}}` n’est pas remplacé ici.** Il n’est résolu que par la liste de la commande `octomind vars`, pas dans les prompts `system`/`welcome`. L’utiliser dans un prompt de rôle laisse le texte littéral : utilisez un chemin absolu ou `{{CWD}}`.

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## Questions fréquentes

- **Pourquoi une surcharge a-t-elle perdu des champs ?** Les entrées de tableau de même nom remplacent toute l’entrée précédente. Copiez le
  rôle, serveur ou commande complet avant de le modifier ; les tables scalaires comme `[model]` fusionnent au contraire en profondeur.
- **Pourquoi un outil manque-t-il ?** Vérifiez les `server_refs` du rôle, les tags exacts d’`auto_bind`, les `tools` du serveur et les
  `allowed_tools` du rôle, puis examinez `/mcp full`. Une référence de rôle du modèle n’installe pas un serveur externe.
- **Pourquoi un réglage de compression est-il ignoré ?** Les clés racine de compression doivent précéder les en-têtes de sa table imbriquée.
  Utilisez `[compression.model]` ; `[compression.decision]` n’est qu’un alias de chargement ancien quand la table actuelle manque.
- **Pourquoi la validation a-t-elle refusé une configuration courte ?** Les configurations existantes sont strictes, pas des surcouches clairsemées sur des défauts
  intégrés. Partez du modèle complet, puis répartissez-le si nécessaire.

## Carte des sources

Défauts et longues chaînes de prompts : [default.toml](../../config-templates/default.toml). Chargement et fusion :
[loading.rs](../../src/config/loading.rs), [merge.rs](../../src/config/merge.rs). Schémas :
[config/mod.rs](../../src/config/mod.rs), [model.rs](../../src/config/model.rs), [roles.rs](../../src/config/roles.rs),
[mcp.rs](../../src/config/mcp.rs), [plugins.rs](../../src/config/plugins.rs),
[layer_trait.rs](../../src/session/layers/layer_trait.rs).

## Voir aussi

- [Référence de la CLI](01-cli-reference.fr.md)
- [Commandes de session](02-session-commands.fr.md)
- [Variables d’environnement](04-environment-variables.fr.md)
- [Guide de configuration](../usage/03-configuration.fr.md)
