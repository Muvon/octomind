# Configuration : modèles, rôles et configuration MCP en TOML

Configurez en TOML les modèles, rôles, outils et limites d’exécution d’Octomind, avec les emplacements des fichiers, l’ordre de fusion et les
surcharges. Ce guide s’adresse aux utilisateurs qui maintiennent leur propre configuration TOML.

## Créer et examiner la configuration

Octomind crée automatiquement la configuration par défaut quand aucune configuration TOML n’existe. Vous pouvez aussi la créer ou
l’examiner explicitement :

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

Au premier lancement interactif d’`octomind` ou `octomind run` sans configuration, la mise en place propose le hub Octomind, votre propre
fournisseur ou de passer avant d’écrire le modèle. `octomind configure` ne modifie que les noms des modèles principal et de compression,
en préservant les commentaires et les autres réglages ; les identifiants sont stockés à part dans le `.env` utilisateur. Si vous choisissez votre propre fournisseur, il propose aussi de configurer les modèles de Besydr, le programme qui vérifie le travail de l’agent, quand Besydr est installé.

Le modèle par défaut est embarqué dans le binaire à partir de `config-templates/default.toml`. Les anciennes configurations sont mises à niveau
automatiquement au chargement ; une migration écrit une sauvegarde versionnée à côté de l’original avant de le remplacer.

## Emplacements des fichiers

| Plateforme | Répertoire de données | Fichier de configuration principal |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

Le répertoire de données contient aussi les sessions enregistrées, les journaux, le cache et les taps. Deux variables d’environnement
déplacent la configuration et l’état :

| Variable | Effet |
|----------|--------|
| `OCTOMIND_DATA_DIR` | Remplace le répertoire de données de la plateforme pour la configuration et le reste de l’état persistant |
| `OCTOMIND_CONFIG_PATH` | Sélectionne un fichier de configuration principal précis ; son parent devient le répertoire de fusion multifichier |

Pour une mise en place persistante séparée, définissez le répertoire de données avant de démarrer Octomind :

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

Pour charger une autre configuration existante, utilisez son chemin absolu. Tous les fichiers TOML voisins se chargent aussi :

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` ne déplace pas les identifiants : le `.env` utilisateur reste sous `<data-dir>/config/`. Les sockets
et fichiers PID locaux à l’hôte utilisent le répertoire d’exécution ou temporaire du système et non `OCTOMIND_DATA_DIR`.

Avec un chemin de configuration personnalisé, `config --show` étiquette toujours sa sortie avec le chemin standard, et
`config --upgrade` vise ce chemin standard. Le chargement normal migre automatiquement le fichier personnalisé sélectionné.

## Réglages principaux

Les réglages racine livrés commencent par ce qui suit. Modifiez ces clés existantes avant tout en-tête de table TOML ; ne les ajoutez
pas sous `[model]`. Laissez `version` au système de migration.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

La valeur `default` est le tag utilisé quand `octomind run` ne reçoit pas de tag. `assistant` est l’agent assistant global du tap intégré
`muvon/tap`. Un rôle local de `[[roles]]` de même nom qu’un agent de tap a priorité sur lui.

Listez les thèmes et choisissez-en un avec :

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

Pour tous les champs racine et les règles de validation, voir la [Référence de configuration](../reference/03-config-reference.fr.md).

## Profils de modèles et usages

Octomind appelle lui-même un modèle pour deux choses :

| Usage | Configuration | Utilisé pour |
|---------|---------------|----------|
| `main` | `[model]` | La conversation de la session active et le maintien de son cache |
| `compression` | `[compression.model]` | Les décisions et résumés de compression de conversation |

`[model]` définit tous les champs, et les autres profils partent de là :

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` et `[roles.model]` acceptent les mêmes champs en surcharges partielles ; les valeurs omises sont héritées de
`[model]`. Le modèle livré donne à la compression son propre profil complet, nommé `octohub:auto`. Un plugin comme
Besydr choisit ses modèles dans sa configuration, pas ici. Les deux modèles de Besydr sont `octohub:auto` par défaut, ce qui demande une connexion au hub ; quand vous choisissez votre propre fournisseur, `octomind configure` propose de les configurer.

Les noms de modèles doivent suivre `provider:model`. Pour la CLI interactive, la priorité du nom de modèle est :

```text
runtime override > active role profile > tap model mapping > main [model]
```

Par exemple, après avoir configuré l’identifiant du fournisseur :

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

Cela change le nom du modèle de la session. La compression garde son propre profil ; configurez-le aussi quand
vous quittez le hub Octomind. Voir [Fournisseurs d’IA](04-providers.fr.md#apporter-vos-propres-clés).

## Rôles et tags

Un nom sélectionne une entrée locale `[[roles]]`, sinon un agent de tap de ce nom. Le tag d’un agent de tap est `<namespace>` pour l’agent de base d’un espace de noms (`developer`) ou `<namespace>:<variant>` pour une variante d’un tap privé (`acme:reviewer`) ; `<namespace>:default` est l’agent de base. Voir [Rôles](06-roles.fr.md)
pour des exemples complets, l’héritage des profils et les permissions d’outils.

## Serveurs MCP

Le registre par défaut déclare trois serveurs MCP intégrés :

| Serveur | Groupe d’outils |
|--------|------------|
| `core` | `recall` quand l’attention de compression ou sa gouvernance est activée |
| `orchestration` | Outils tap, schedule et monitor |
| `runtime` | Gestion de MCP, des compétences et des capacités |

Les serveurs externes utilisent `http` ou `stdio`. Pour stdio, définissez `PROJECT_MCP_COMMAND` sur le chemin absolu de l’exécutable de votre serveur
MCP installé ; cet exemple suppose qu’il parle MCP sur stdio sans argument. Ajoutez à `args` ses arguments obligatoires
si nécessaire. Exportez le chemin dans le shell qui lancera Octomind (remplacez le chemin fourni) :

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

Enregistrez cette définition sous `mcp-project.toml` dans le répertoire de configuration :

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Puis démarrez le rôle correspondant et examinez le serveur :

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` compare des noms de rôles exacts. Pour une référence nouvellement ajoutée, il
ajoute aussi une attribution `project_tools:*` quand le rôle a une liste d’autorisation non vide. L’enregistrement seul n’active pas un serveur ;
utilisez `auto_bind` ou les `server_refs` d’un rôle. Les valeurs d’en-têtes HTTP acceptent `{{ENV:KEY}}` ; sans en-tête `Authorization`
explicite, le client HTTP peut
utiliser la découverte d’autorisation MCP. Voir [Outils MCP](07-mcp-tools.fr.md) et la [Référence
de configuration](../reference/03-config-reference.fr.md#mcp) pour la mise en place HTTP.

## Configuration à plusieurs fichiers

Octomind fusionne tous les fichiers `*.toml` du répertoire de configuration sélectionné :

1. `config.toml` se charge en premier.
2. Les autres fichiers TOML ordinaires se chargent par ordre alphabétique.
3. Les fichiers nommés `mcp-*.toml` se chargent en dernier ; `mcp.toml` est un fichier ordinaire.
4. Les tables se fusionnent récursivement et les valeurs scalaires ultérieures remplacent les précédentes.
5. Les tableaux de tables sont concaténés ; les entrées de même `name` sont dédoublonnées en gardant la dernière.
6. Les autres tableaux sont remplacés par la valeur ultérieure.

Un fichier comme `mcp-project.toml` est ainsi une surcharge explicite d’un serveur de même nom déclaré plus tôt. La dernière
entrée de même nom remplace l’entrée entière, répétez donc tous les champs obligatoires du serveur ou du rôle. Seul le nom de fichier littéral
`config.toml` a la première priorité, même quand `OCTOMIND_CONFIG_PATH` est définie.

Par exemple, placez cette surcharge partielle dans `settings.toml` à côté de `config.toml`, puis validez le résultat fusionné :

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Recharger un processus en marche (Unix)

Avant d’envoyer SIGHUP, confirmez que le processus en marche est Octomind 0.80.2 ou plus récent. Les versions plus anciennes peuvent se terminer
sur SIGHUP. Si vous ne pouvez pas confirmer la version en marche, n’envoyez pas le signal.

Après avoir enregistré les fichiers de configuration, envoyez SIGHUP au processus Octomind :

```bash
kill -HUP <pid>
```

Sur SIGHUP, `octomind run` interactif et démon, `octomind acp` et `octomind server`
relisent le répertoire de configuration d’origine dans l’ordre de fusion habituel, avec les surcharges
`-c` d’origine. Le rechargement ne crée ni ne migre de fichiers et ne relit pas `.env`.
Si le processus refuse un rechargement, il en donne la raison sur stderr ou dans les journaux du service
et garde active la dernière configuration acceptée. Corrigez les fichiers et renvoyez le signal.
Les modèles de rôle par défaut et configurés modifiés, les surcharges de modèle
`[taps]` nouvelles ou modifiées et les modèles de compression explicites nouveaux ou modifiés (`[compression.model]`
`name`) doivent passer la même vérification locale d’identifiants qu’une nouvelle session. Retirer une surcharge de tap
ou de modèle de compression explicite exige un redémarrage, car le modèle
de repli peut dépendre de la définition d’agent chargée au démarrage.
Les sélections inchangées ne sont pas revérifiées à la publication, et aucun fournisseur n’est
contacté. Avec des fichiers de configuration fractionnés, finissez de les écrire tous avant d’envoyer le signal.

Le même processus continue de tourner, et les sessions existantes et connexions WebSocket
restent ouvertes. Les nouvelles sessions et la requête ou le tour de boîte de réception suivant utilisent les changements acceptés,
comme les modèles par défaut, les limites de requêtes et les commandes configurées. Les tours en cours
gardent leur configuration.

Une session existante affiche un avis quand elle applique le rechargement, pas à l’arrivée
du signal. La CLI l’écrit sur stderr ; JSONL et WebSocket envoient une trame `status`,
et ACP envoie une mise à jour de pensée de l’agent. L’avis nomme le nouveau modèle s’il a changé,
ou le modèle conservé et pourquoi si la session n’a pas pu changer. Dans la CLI, cet avertissement
est surligné en jaune quand la couleur est activée.

Les transcriptions existantes gardent leurs messages système et d’accueil initiaux. Les choix
de modèle explicites de la session (dont `--model` et `/model`) et les modèles restaurés
depuis le disque sont préservés, comme les surcharges `/loglevel` de WebSocket (y compris à travers
les changements de rôle) et les modes de sortie structurée de WebSocket et ACP. Si un nouveau profil
ne peut pas appliquer le schéma JSON d’une session existante, ou si son modèle de remplacement échoue
à la validation des identifiants du fournisseur, la session garde son modèle et ses réglages de requête
précédents tout en adoptant les autres réglages rechargeables. Un rechargement compatible ultérieur peut
mettre à jour le profil. Les clients WebSocket utilisant `commands_v1` reçoivent un menu de commandes à jour
à leur prochaine liaison de session, pas à l’arrivée du signal.

Redémarrez pour changer l’appartenance des rôles ou le rôle par défaut, les entrées de serveurs MCP
(URL, commandes, outils et délais compris), les permissions d’outils par rôle ou globales, le
code mode, les correspondances de capacités ou attributions automatiques, ou les interrupteurs d’attention et de gouvernance
qui touchent les outils. Le bac à sable, les définitions de plugins, la télémétrie, la source
du tap intégré, l’adresse d’écoute WebSocket, les origines autorisées et le jeton de connexion sont
des réglages de démarrage. Les changements de `skills.auto_activation`, des définitions de webhooks
(`[[hooks]]`) ou de `max_session_tokens_threshold` exigent aussi un redémarrage ; un rechargement
contenant l’un de ces changements est refusé en entier. Le rechargement ne redémarre pas les connexions MCP
existantes et ne reconstruit pas leurs tables d’outils. Windows ne prend pas en charge ce signal.

## Surcharges de taps et de capacités

`[capabilities]` sélectionne un fichier de fournisseur dans un tap. Quand une capacité n’a pas de surcharge, son nom de fournisseur est
`default` :

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` ne change que le nom du modèle d’un agent de tap ; le reste du profil principal reste hérité tant qu’un
profil de rôle actif ne le remplace pas :

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

Ces exemples exigent le fichier de fournisseur de capacité sélectionné dans un tap et le modèle sélectionné dans Ollama. Appliquez l’une ou l’autre
surcharge à la table existante, puis lancez :

```bash
octomind run developer
```

Le tap intégré et la révision à servir se règlent avec `[registry] tap` et `ref` ; voir la [Référence de configuration](../reference/03-config-reference.fr.md).

## Instructions du projet et variables de modèle

Quand `AGENTS.md` existe dans le répertoire de travail, Octomind charge son contenu non vide dans une nouvelle session comme instructions
du projet et développe les mêmes espaces réservés que le texte `system` et `welcome` des rôles.

Par exemple, placez ce texte dans l’`AGENTS.md` de votre projet :

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| Espace réservé | Valeur |
|-------------|-------|
| `{{CWD}}` | Répertoire de travail courant |
| `{{ROLE}}` | Rôle actif, ou `unknown` quand aucun rôle n’a été fourni à l’expansion |
| `{{DATE}}` | Date et fuseau horaire courants |
| `{{SHELL}}` | Informations sur le shell courant |
| `{{OS}}` | Informations sur le système d’exploitation |
| `{{BINARIES}}` | Outils de développement détectés |
| `{{GIT_STATUS}}` | État Git, ou chaîne vide s’il est indisponible |
| `{{GIT_TREE}}` | Arborescence du projet, ou chaîne vide si elle est indisponible |
| `{{README}}` | Contenu du README racine, ou chaîne vide s’il est indisponible |
| `{{SYSTEM}}` | Informations combinées sur le shell, l’OS, le répertoire et les outils |
| `{{CONTEXT}}` | Contexte combiné README, état Git et arborescence |

Examinez les valeurs de contexte avec :

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars` indique en plus `{{HOME}}`, mais `{{HOME}}` n’est pas développé dans les prompts de rôles ni dans `AGENTS.md`.
À l’inverse, l’expansion des prompts de rôles gère `{{ROLE}}`, alors que la commande `vars` seule n’a aucune valeur de rôle actif à
lister.

## Dépannage

**Pourquoi une modification de configuration est-elle ignorée ?** Vérifiez les fichiers chargés ensuite dans le répertoire de fusion, et que la clé se trouve sous
le bon en-tête de table. Validez après modification :

```bash
octomind config --validate
octomind config --show
```

**Pourquoi mon identifiant exporté perd-il face à une autre valeur ?** L’ordre de chargement est : environnement du shell, `<data-dir>/config/.env`
de l’utilisateur, puis `.env` du répertoire de travail ; chaque fichier ultérieur remplace les précédents. Voir [Fournisseurs
d’IA](04-providers.fr.md#priorité-des-fichiers-denvironnement) pour des exemples.

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md) — référence complète des champs
- [Variables d’environnement](../reference/04-environment-variables.fr.md) — variables d’exécution et d’identifiants
- [Fournisseurs d’IA](04-providers.fr.md) — passerelles de modèles et mise en place des fournisseurs
- [Compression](08-compression.fr.md) — comportement et configuration de la compression
- [Plugin Besydr](14-supervisor.fr.md) — la liste `plugins` et ce que Besydr fait pour octomind
- [Workflows](09-workflows.fr.md) — configuration des workflows externes
