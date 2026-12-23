# Guide de migration : mettre à niveau Octomind et sa configuration

Utilisez ce guide pour mettre à niveau une installation Octomind existante ou porter une configuration écrite à la main vers le schéma actuel de
configuration, la version 32. Il couvre les changements de configuration des modèles et des outils, et la récupération quand une mise à niveau ne charge pas.

## Sauvegarder et mettre à niveau

Le chargement de la configuration peut mettre à niveau le fichier choisi avant qu’un gestionnaire de commande ne s’exécute, y compris pour `config --show` et
`config --validate`. Sauvegardez d’abord tout le répertoire de configuration pour inclure les fichiers voisins.
Sous Linux/macOS, avec l’emplacement de configuration standard :

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

Choisissez une destination de sauvegarde libre si `.before-upgrade` existe déjà. La chaîne de migration enregistrée met à niveau
les anciens fichiers vers le schéma `35` ; une version absente est traitée comme `0`. Elle crée une sauvegarde avant de remplacer le fichier
choisi de façon atomique et affiche le chemin de la sauvegarde. Elle ne transforme que les champs qui relèvent de ses étapes : une version
mise à niveau ne prouve pas qu’une ancienne configuration a tous les champs aujourd’hui obligatoires.

Ne modifiez pas `version` pour forcer ou sauter une migration. `--upgrade` ne répare pas les fichiers déjà à jour.

### Emplacement du fichier de configuration

| Réglage | Ce qu’il désigne |
|---|---|
| Défaut sous Linux/macOS | `~/.local/share/octomind/config/config.toml` |
| Défaut sous Windows | AppData local `octomind\config\config.toml` |
| `OCTOMIND_DATA_DIR` | Racine des données : configuration, sessions, identifiants, journaux et autres états persistants |
| `OCTOMIND_CONFIG_PATH` | Fichier de configuration à charger et mettre à niveau ; son parent fournit les fichiers TOML voisins |

Les anciens emplacements de configuration ne sont pas recherchés. Pour migrer un fichier rangé ailleurs, donnez son chemin complet.
Par exemple, si votre ancien fichier est `~/.config/octomind/config.toml` :

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

Ce démarrage met à niveau le fichier choisi avant de valider la configuration fusionnée. Le gestionnaire explicite
`config --upgrade` vise `<data-root>/config/config.toml`, même quand `OCTOMIND_CONFIG_PATH` désigne
un autre fichier ; utilisez la commande de validation ci-dessus pour un chemin personnalisé. Le `.env` de portée utilisateur reste sous
`<data-root>/config/`.

### Découper une configuration monolithique

Le chargeur fusionne d’abord `config.toml`, puis les autres fichiers `*.toml` par ordre alphabétique, puis les `mcp-*.toml` par ordre alphabétique
en dernier. Les tables fusionnent récursivement ; les entrées de même nom dans les tableaux comme `[[roles]]` et `[[mcp.servers]]` sont remplacées
en entier par la dernière. Les tableaux scalaires comme `server_refs` sont remplacés.

Gardez les sauvegardes hors de ce répertoire ou avec un suffixe autre que `.toml`. Déplacez des entrées de serveurs complètes vers un fichier voisin
`mcp-servers.toml`, par exemple :

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

Cela remplace toute entrée `runtime` antérieure. La chaîne de mise à niveau versionnée s’exécute sur le fichier de configuration choisi, pas sur chaque
fichier voisin ; vérifiez aussi dans les surcouches les anciennes clés, les rôles en double et les types de serveurs.

## Format des profils de modèle et des fournisseurs

La version `12` déplace l’ancienne chaîne de modèle au premier niveau et les réglages de génération à plat vers `[model]`.
Cet exemple complet garde un choix explicite de fournisseur et de modèle :

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

Tous les noms de modèles exigent le format `provider:model`. Octomind fait des requêtes pour deux usages à lui, la conversation
principale et la compression ; un rôle peut remplacer le profil principal :

| Profil | Usage et héritage |
|---|---|
| `[model]` | Base principale complète obligatoire |
| `[roles.model]` | Surcharge partielle pour les requêtes principales de ce rôle ; les champs omis héritent du principal |
| `[compression.model]` | Décisions de compression et résumés ; les champs omis héritent du principal |

La migration de version `12` renomme `[compression.decision]` en `[compression.model]` et sa clé `model` en `name`.
Les réglages de modèle du superviseur qu’elle imbriquait dans `[supervisor.model]` ont disparu avec le superviseur à la version 32 ;
voir la [référence de la version 32](#version-32-supervisor-moved-to-a-plugin). Le bloc de compression migré remplit les paramètres
manquants à partir du modèle ; vérifiez ces valeurs explicites si vous vouliez qu’elles suivent les changements du profil principal.

Pour partager les réglages principaux en ne remplaçant que le nom du modèle de compression, remplacez le bloc existant par :

```toml
[compression.model]
name = "octohub:auto"
```

Les correspondances de taps et les champs `model` des étapes de workflow restent des chaînes, pas des tables de profil. Une surcharge de tap en configuration ressemble à :

```toml
[taps]
"developer" = "octohub:auto"
```

Les profils principal et de compression livrés utilisent `octohub:auto`. La migration n’oblige pas à remplacer
un choix de modèle volontaire par ce défaut. Authentifiez le défaut avec :

```bash
octomind login
```

Voir [Fournisseurs](../usage/04-providers.fr.md) pour les identifiants propres à chaque fournisseur.

### Les clés d’API viennent de l’environnement seulement

Les identifiants des fournisseurs sont lus dans l’environnement. Retirez les anciens blocs de fournisseur portant un `api_key` après
avoir déplacé les identifiants dans votre environnement. `octomind login` enregistre `OCTOHUB_API_KEY` dans le `.env` de portée utilisateur ;
`config --api-key` indique seulement que les clés dans le fichier de configuration ne sont pas prises en charge. Pour un autre fournisseur, mettez
votre clé délivrée par ce fournisseur :

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Les valeurs du `.env` de projet l’emportent sur celles du `.env` de portée utilisateur, qui l’emportent sur l’environnement du processus. Voir
[Problèmes courants](01-common-issues.fr.md#key-not-found) si une ancienne clé continue de gagner.

## Configuration des rôles

Remplacez les anciennes tables de rôles nommées par une entrée `[[roles]]` complète. Pour un rôle local utilisant les serveurs intégrés :

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| Ancien réglage | Action actuelle |
|---|---|
| Tables nommées comme `[developer]` | Utilisez `[[roles]]` avec `name`, `system` et `welcome` |
| `enabled` de rôle | Retirez-le ; les rôles définis sont sélectionnables |
| `enable_layers` ou `workflow` de rôle | Retirez-le ; utilisez la CLI des workflows externes pour l’orchestration en plusieurs étapes |
| Réglages de modèle de rôle à plat | Placez les surcharges prises en charge dans `[roles.model]` |
| MCP `enabled` | Choisissez les serveurs avec `[roles.mcp].server_refs` et accordez les outils avec `allowed_tools` |

Démarrez le rôle local ci-dessus avec :

```bash
octomind run developer
```

Le `default` racine vaut `assistant` dans le modèle et s’applique quand `run`, `acp` ou `server` ne reçoivent pas de tag.
Pour faire de votre nouveau rôle local le défaut, placez ceci avant tout en-tête de table :

```toml
default = "developer"
```

## Configuration MCP

Utilisez des entrées de serveurs explicites au lieu des anciens `[mcp].enabled` ou listes `providers` :

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

Chaque serveur a son type, son délai et sa liste d’outils. Choisissez les serveurs statiques par `server_refs` ou une correspondance exacte
d’`auto_bind`. Un `allowed_tools` de rôle vide signifie aucun filtrage par liste ; une liste non vide exige les autorisations correspondantes.

### Déplacement de l’espace de noms d’exécution

La surface intégrée actuelle est répartie sur trois serveurs :

| Serveur | Outils actuels |
|---|---|
| `core` | `recall`, annoncé quand l’attention de compression ou sa gouvernance est activée |
| `runtime` | `mcp`, `skill`, `capability` |
| `orchestration` | `tap`, `schedule`, `monitor` |

Il n’y a pas d’outil MCP `plan`. Un plugin définit le plan et `/plan` l’affiche.
Ajoutez les blocs de serveurs manquants à une configuration écrite à la main ; ils sont déjà dans le modèle :

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

L’exemple de rôle local ci-dessus donne accès à ces serveurs. Retirez les références et les autorisations des serveurs inutiles.
Pour déléguer, accordez explicitement `orchestration:tap`. La configuration v36 retire l’enveloppe ACP d’origine ;
les entrées `[[agents]]` personnalisées exigent une migration à la main vers des rôles de tap. Examinez les outils dans une nouvelle session :

```text
/mcp list
/plan
```

### Le système de fichiers est externe ; les serveurs de processus utilisent `stdio`

`filesystem` n’est pas intégré. La configuration par défaut n’a pas d’entrée de serveur pour lui ; la configuration de tap ou de capacité peut
fournir un serveur externe. Le seul `server_refs` d’un rôle ne crée pas ce serveur.

Si votre configuration déclare `filesystem` en `type = "builtin"`, retirez ce bloc quand le tap choisi fournit le
serveur. Si la configuration du serveur est à vous et qu’`octofs` est installé, remplacez-le par :

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Utilisez le nom de rôle exact dans `auto_bind` ; pour le rôle local ci-dessus, mettez `["developer"]`.
Les serveurs liés automatiquement reçoivent aussi une autorisation générique quand la liste d’autorisation du rôle n’est pas vide.

Le type de serveur en TOML est `"stdio"`, jamais `"stdin"`. La chaîne de mise à niveau ne réécrit pas les types de serveurs et ne remplace pas
les déclarations de système de fichiers intégré. Voir [Problèmes courants](01-common-issues.fr.md#tool-not-found) pour le câblage statique des rôles.

## Configuration des commandes

Placez les commandes invoquées par l’utilisateur dans `[[commands]]`. Voici l’entrée `reduce` livrée ; remplacez une entrée périmée
au lieu d’en ajouter une autre du même nom :

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` n’existe plus. Supprimez les anciennes entrées : `octomind config --validate` les signale comme clés inconnues et sort avec 1.
La `command` choisit un processus ACP et un rôle ; les réglages de modèle, de prompt système et MCP appartiennent à ce rôle.
Le modèle inclut le rôle `reduce` utilisé ci-dessus.

| Champ | Exigence |
|---|---|
| `name`, `description`, `command` | Chaînes obligatoires |
| `input_mode`, `output_mode`, `output_role` | Obligatoires ; ici, tout l’historique est remplacé par la sortie de l’assistant |
| `workdir` | Optionnel ; vaut `"."` par défaut |

Retirez les anciens champs `builtin`, `enabled`, `enable_tools`, `model` et `max_tokens`. Lancez la commande
dans une session avec :

```text
/run reduce
```

### Migration de la configuration des workflows

`[[workflows]]` dans la configuration principale et les champs `workflow` de rôle ne sont pas le schéma de workflow actuel.
Portez les anciennes définitions de workflow dans des fichiers autonomes en suivant [Workflows](../usage/09-workflows.fr.md).
Vous pouvez lancer un fichier depuis le shell avec `octomind workflow <file.toml>` ou utiliser `/workflow <name> <input>`
dans une session pour les workflows de taps. Une fois un fichier autonome enregistré sous `workflow.toml` dans votre projet :

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` valide la définition et affiche un plan sans exécuter les étapes. L’exécution exige un stdin non vide ;
`--format jsonl` expose les résultats des étapes et le coût agrégé sur stdout. Gardez les fichiers de workflow hors du répertoire de configuration,
où tout `.toml` serait sinon traité comme de la configuration.

## Commandes de la CLI et de session

`octomind run` prend un tag optionnel, pas un argument de message. Pour porter une invocation unique, passez le prompt par un pipe :

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| Surface | Comportement actuel |
|---|---|
| `/save` | Non prise en charge ; les sessions s’enregistrent automatiquement, y compris à la sortie normale de la CLI |
| `/skill` | Liste les compétences ; un nombre choisit une page, `*` filtre, un nom exact active ou désactive |
| `/plan` | Affichage en lecture seule du plan défini par un plugin ; pas de plan sans plugin |
| `/done` | Force la compression à une limite de tâche explicite |
| `/help` | Affiche la liste des commandes de session |

Pour la découverte et l’inspection :

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

Pour activer ou désactiver une compétence, remplacez `NAME` par un nom exact renvoyé par `/skill` :

```text
/skill NAME
```

Voir [Commandes de session](../reference/02-session-commands.fr.md) pour l’ensemble complet des commandes.

## Questions fréquentes sur la mise à niveau

### Pourquoi la validation échoue-t-elle avant `--upgrade` ?

La CLI charge et valide la configuration avant d’exécuter la commande. Un TOML invalide ou un fichier voisin incompatible peut
l’arrêter là. Corrigez le fichier nommé dans l’erreur, comparez les champs obligatoires avec
[le modèle](../../config-templates/default.toml), puis réessayez :

```bash
octomind config --validate
```

Un fichier déjà marqué `35` n’est pas migré de nouveau. Ne baissez pas sa version pour réparer des champs manquants ; restaurez les
champs manquants à partir du modèle dans leurs tables propres. En particulier, placez les clés scalaires de compression avant les en-têtes
imbriqués `[compression.attention]` ou `[compression.model]`.

### Pourquoi un rôle ou un serveur a-t-il perdu des réglages ?

Une entrée de tableau ultérieure de même nom remplace toute l’entrée antérieure. Examinez tous les fichiers `.toml` voisins, surtout
`mcp-*.toml`, et gardez l’entrée de rôle ou de serveur complète qui gagne. Examinez ensuite la configuration chargée et une nouvelle session :

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### Comment récupérer la configuration précédente ?

Utilisez la copie du répertoire faite avant la mise à niveau. Sous Linux/macOS, après avoir arrêté les sessions qui pourraient enregistrer la configuration,
écartez le répertoire mis à niveau et recopiez la sauvegarde à sa place (choisissez une destination `.after-upgrade` libre) :

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

Pour un emplacement personnalisé, utilisez plutôt le répertoire sauvegardé. Démarrer le binaire actuel avec l’ancienne configuration restaurée la met à niveau de nouveau. Une configuration plus récente que le schéma géré par le binaire est refusée ; utilisez un binaire
compatible ou sa sauvegarde correspondante au lieu de changer le numéro de version.

## Référence de migration de la compression et du superviseur

Ce sont les transformations implémentées par la chaîne enregistrée ; inutile de les appliquer à la main à une
ancienne configuration principale prise en charge :

| Version cible | Transformation |
|---|---|
| `3` | Ajoute `compression.analysis_findings_max_tokens` et la configuration de l’attention si elles manquent |
| `4` | Remplace `compression.pressure_levels` par `threshold` |
| `5` | Ajoute les réglages manquants de barrière et de plan du superviseur |
| `6` | Retire les réglages d’indices de compression obsolètes |
| `7` | Retire les juges, la barrière de délégation, les réglages de détecteurs et les budgets de barrière et de plan obsolètes du superviseur |
| `8` | Retire `compression.decision.ignore_cost` |
| `9` | Ajoute `supervisor.condense.adaptive` (défaut du modèle `false`) |
| `10` | Retire `backend`, `store` et `retrieve` de l’apprentissage ; l’apprentissage du superviseur utilise des fichiers |
| `11` | Ajoute `supervisor.learning.evolution.enabled` (défaut du modèle `false`) |
| `12` | Imbrique les profils de modèle et retire les réglages de modèle séparés des sous-systèmes du superviseur |
| `18` | Ajoute les seuils de contrôle en ombre de `supervisor.learning.evolution` (`min_samples`, `noise_margin`, `cost_allowance`, `cost_per_gain`, `max_trial_uses`) |
| `14`–`17`, `19` | Étapes retirées d’insertion de tables d’évaluation ; les valeurs anciennes existantes sont traduites par la version 22 |
| `20` | Ajoute la section de calibration du minutage |
| `21` | Ajoute la section optionnelle de rétrospective |
| `22` | Déplace le routage d’évaluation vers `[decision]` ; réunit par OU les six anciens interrupteurs du superviseur dans `decision.supervisor` |
| `27` | Ajoute la section optionnelle de conseil |
| `32` | Retire `[supervisor]` et `[decision]`, déplace `max_identical_rounds` à la racine, ajoute l’entrée du plugin Besydr ; voir ci-dessous |
| `35` | Réécrit les anciens tags du tap communautaire vers les agents actuels (par exemple `content:editor` vers `writer`) dans `default`, les clés `[taps]`, les `roles` de plugins et les `auto_bind` MCP, dans `config.toml` et les autres fichiers `.toml` voisins ; tout autre tag, y compris une variante d’un tap privé comme `acme:reviewer`, reste tel quel. Elle affiche une ligne par tag réécrit. Elle retire aussi un rôle local `assistant` égal à celui que livrait l’ancien modèle (un rôle modifié reste, avec un avis qu’il masque l’agent de tap), et ajoute `registry.tap` et `registry.ref` du modèle |

La version `22` préserve les anciennes valeurs et commentaires de modèle, rappel, compétences, capacités et compression.
Les anciens interrupteurs authorizer, condense, distill, plan, gate et evolution deviennent un seul drapeau `supervisor` : tout interrupteur
à true active les décisions de superviseur éligibles et la notation d’évolution. Les drapeaux obligatoires manquants viennent du modèle ;
des valeurs mal formées et des tables anciennes et nouvelles en conflit interrompent la mise à niveau avant toute écriture. Les tables anciennes non migrées aux
limites d’un seul fichier, d’une surcharge de répertoire ou d’un manifeste d’agent sont refusées. Un `decision.model` vide ou absent désactive
le routage ; les cinq booléens restent obligatoires, et les clés `decision` inconnues sont refusées.

La version `4` préserve un seuil existant ; sinon elle prend le plus bas des anciens seuils de niveaux de pression, ou la
valeur du modèle quand aucun ancien seuil n’existe.

Le déclencheur de compression livré est de `120000` tokens. Pour rétablir le réglage de compression actuel, mettez à jour cette clé dans sa
table existante ; ceci est un fragment, pas une configuration complète :

```toml
[compression]
threshold = 120000
```

### Version 32 : le superviseur est passé dans un plugin

Avant la version 32, octomind avait un superviseur intégré : le contrôle d’achèvement, l’autorisation des outils, les leçons tirées des
sessions, la condensation des longues sorties d’outils, un gestionnaire de plan et des compétences et règles générés. Ce code a quitté
octomind. [Besydr](https://besydr.com/docs), un programme distinct, fait ce travail comme plugin. La mise à niveau vers la version 32
fait ce qui suit à `config.toml` :

| Changement | Détail |
|---|---|
| `[supervisor]`, toutes les tables `[supervisor.*]` et `[decision]` sont retirées | Octomind ne les lit plus. |
| Les tables retirées sont sauvegardées | Inchangées, commentaires compris, dans `besydr-carry/supervisor.toml` du répertoire de configuration, à côté de `config.toml`. Besydr lit ce fichier une fois, à sa première exécution, et reprend les réglages dans son propre fichier de configuration. Le fichier n’est écrit que si l’ancienne configuration avait l’une des deux tables. Un message avec le chemin s’affiche pendant la mise à niveau. |
| `max_identical_rounds` passe à la racine | La valeur de `supervisor.max_identical_rounds` est conservée ; octomind arrête toujours lui-même les tours d’outils répétés. |
| Une entrée `plugins` nommée `besydr` est ajoutée | Sauf si un plugin de ce nom est déjà listé. Si vous aviez `supervisor.enabled = false`, l’entrée reçoit `enabled = false`. |

Besydr s’installe à la première utilisation : quand le programme `besydr` est introuvable, octomind le télécharge depuis la version signée
que nomme l’entrée et ne le met jamais à jour de lui-même. Les leçons qu’octomind avait apprises sont importées par Besydr à sa première
exécution. La commande `/learning` vient désormais du plugin, et la commande cachée `octomind distill` a disparu.
La commande `octomind evaluate` est retirée. Octomind n’a pas de modèle d’évaluation à lui ; Besydr répond aux jugements.

Pour continuer à faire tourner octomind comme simple boucle d’agent, mettez `enabled = false` sur l’entrée `besydr` ou supprimez-la ; voir
[Plugins](../usage/14-supervisor.fr.md) et la [référence de configuration](../reference/03-config-reference.fr.md#plugins).

## Voir aussi

- [Problèmes courants](01-common-issues.fr.md) : dépannage des identifiants, de MCP, des sessions et du transport
- [Configuration](../usage/03-configuration.fr.md) : disposition et fusion de la configuration
- [Référence de configuration](../reference/03-config-reference.fr.md) : champs et valeurs par défaut actuels
- [Outils MCP](../usage/07-mcp-tools.fr.md) : configurer les serveurs et l’accès aux outils
- [Workflows](../usage/09-workflows.fr.md) : définitions de workflows autonomes
