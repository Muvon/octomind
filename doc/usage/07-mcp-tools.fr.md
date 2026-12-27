# Référence des outils MCP : ajoutez des serveurs MCP à votre agent en CLI

Ajoutez des serveurs MCP à Octomind, un client MCP, et examinez les outils disponibles dans la session de votre agent en CLI grâce à cette référence.
Elle couvre les contrôles intégrés, les capacités des taps, les serveurs MCP externes et les outils locaux au projet.

## Pour commencer

Démarrez une session, puis examinez sa surface d’outils réelle :

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` montre les schémas annoncés par vos serveurs activés. Les exemples JSON ci-dessous sont des arguments de l’outil MCP nommé,
pas des commandes slash ; là où plusieurs objets sont montrés, faites un appel d’outil par objet.

## Architecture

Octomind livre trois serveurs MCP intégrés (`core`, `orchestration`, `runtime`), plus un serveur `local` découvert
automatiquement pour les scripts du projet :

| Serveur | Type | Description |
|--------|------|-------------|
| `core` | intégré | Récupération de la mémoire de session (`recall` quand l’attention ou la gouvernance est activée, `context` dans les agents démarrés par `tap`) et `code` (des scripts qui appellent les outils externes ; voir [plus bas](#appeler-des-outils-externes-depuis-des-scripts-outil-code)) |
| `orchestration` | intégré | Délégation (`tap`), messages et appels d’outils planifiés (`schedule`) et flux d’événements (`monitor`) |
| `runtime` | intégré | Modifier la session en cours : ajouter des serveurs MCP (`mcp`), charger des compétences (`skill`), activer des capacités (`capability`) |
| `local` | intégré | Outils en scripts shebang propres au projet, découverts automatiquement dans `<workdir>/.agents/tools/`. Voir [Outils locaux](17-local-tools.fr.md). |

Les outils de système de fichiers viennent de serveurs externes comme `octofs` ; Octomind ne les implémente pas. Pour les activer, utilisez une capacité
installée (un ensemble nommé de serveurs MCP provenant d’un tap) ou configurez le serveur vous-même.

Le plan est fait par un plugin (Besydr, quand il est installé et activé) plutôt que par un outil MCP. Octomind garde l’état du plan
qu’écrit le plugin et le montre avec `/plan`. Voir [le plugin Besydr](14-supervisor.fr.md).

D’autres serveurs peuvent être ajoutés par la configuration `[[mcp.servers]]`, de type `http` ou `stdio`.

## Configurer des serveurs MCP externes

### Ajouter des serveurs HTTP

Remplacez le point de terminaison par l’URL de votre serveur et mettez dans `CUSTOM_API_TOKEN` son token avant de démarrer Octomind. Ajoutez
`auto_bind` ou référencez le serveur depuis votre rôle pour qu’il devienne visible.

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` est envoyé à chaque requête. Les valeurs peuvent utiliser des espaces réservés `{{ENV:KEY}}` ; un serveur dont les espaces réservés renvoient à
des variables non définies ou vides ne peut pas se connecter, et c’est journalisé comme erreur de démarrage. Quand un en-tête `Authorization` est configuré, il est utilisé tel quel
et la découverte OAuth est désactivée pour ce serveur ; sinon, Octomind lance la découverte d’autorisation MCP (RFC 9728) et
tente une authentification OAuth quand le serveur l’exige.

Placez dans l’environnement le token émis par votre serveur avant le lancement :

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### Ajouter des serveurs stdio

Cet exemple exige que votre module MCP Python `my_mcp_server` soit installé. `env` passe des valeurs à l’enfant et
`cwd` fixe son répertoire de travail. Remplacez ces valeurs propres au déploiement par les réglages de votre serveur.

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

Pour les appels d’outils, `timeout_seconds` est une échéance d’inactivité plutôt qu’une limite de durée totale : chaque notification de progression MCP
la réinitialise. Les appels restent bornés par un plafond absolu de 20 fois cette valeur. Pendant que vous répondez à une question du serveur pour
l’appel (voir [Questions du serveur](#questions-du-serveur-élicitation)), les deux échéances sont suspendues : l’échéance d’inactivité repart à
la fermeture de la question et le plafond absolu recule de la durée pendant laquelle elle est restée ouverte. Après un dépassement, l’achèvement et les effets
de bord peuvent être inconnus : examinez l’état avant de réessayer ; préférez une opération plus étroite, un workflow en arrière-plan ou avec moniteur, ou
une tâche MCP pour un travail naturellement long.

### Questions du serveur (élicitation)

Un serveur MCP peut vous demander une saisie au milieu d’un appel d’outil : confirmer un remboursement, choisir un environnement, compléter un
détail manquant ou ouvrir une page de connexion. C’est l’élicitation MCP. Octomind y répond partout où une personne est présente :

| Où tourne la session | Comment vous répondez |
|---|---|
| CLI interactive (`octomind run`) | Une invite dans le terminal : une ligne par champ, avec contrôle de type, puis `Send? [Y/n]`. Ctrl+C annule. Les questions d’URL montrent l’URL complète et son domaine et ne l’ouvrent qu’après votre confirmation. |
| Client WebSocket (`octomind server`) | Le client reçoit une trame `elicitation` et y répond, quand il s’est lié avec la capacité `elicitation_v1` ([Serveur WebSocket](../integration/01-websocket-server.fr.md)). |
| Client ACP (`octomind acp`) | Transmise en `elicitation/create` ACP quand le client a annoncé `clientCapabilities.elicitation` ([Protocole ACP](../integration/02-acp-protocol.fr.md)). |

La question est **refusée** sans rien demander quand personne ne peut répondre : exécutions par pipe et avec `--format`, sous-agents et
tâches en arrière-plan, clients qui n’ont pas activé cette fonction, et appels qu’Octomind ne peut pas attribuer à une seule session (voir ci-dessous). Votre
réponse (accepter avec les valeurs, refuser ou annuler) repart inchangée vers le serveur. Une question ouverte se termine en
`cancel` quand son appel d’outil se termine, quand la session se ferme, ou quand le client WebSocket qui y répond se déconnecte sans
qu’un autre prenne le relais.

Les serveurs en MCP 2026-07-28 renvoient leur question dans le résultat de l’appel d’outil, elle atteint donc toujours la bonne
session. Les serveurs plus anciens la poussent pendant l’appel : par HTTP elle porte l’appel auquel elle appartient, mais pas par stdio ;
quand des appels d’outils de plusieurs sessions attendent le même serveur stdio (un démon servant plusieurs
clients), la question est donc refusée plutôt que devinée. Octomind propose aux anciens serveurs le protocole 2025-11-25, le premier avec des
questions d’URL.

### Liaison automatique aux rôles

Utilisez des tags de rôle exacts. Cet exemple active le serveur pour l’un ou l’autre des rôles listés :

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### Filtrage des outils

Utilisez les noms annoncés par votre serveur ; `search` et `get_record` ci-dessous sont des exemples de noms propres à un serveur.

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### Fichiers de surcharge (mcp-*.toml)

Les fichiers nommés `mcp-*.toml` ont un ordre de chargement particulier : ils sont chargés **après** tous les autres `*.toml`,
quel que soit l’ordre alphabétique. Ils peuvent ainsi remplacer de façon fiable les serveurs de même nom.

**Cas d’usage : persister des serveurs dynamiques**

Avec `mcp(action="persist", name="my_server")`, Octomind écrit :

- fichier : `<config_dir>/mcp-my_server.toml`
- contenu : la configuration complète du serveur ; les serveurs activés reçoivent `auto_bind = ["<current_role>"]`, les désactivés le voient effacé

Au démarrage suivant, ce fichier est chargé après tous les autres, il :

1. écrase tout serveur existant nommé `my_server` (le dernier gagne pour les entrées de même nom)
2. se lie automatiquement au rôle qui l’a persisté si le serveur était activé à ce moment

**Exemple de fichier de surcharge persisté :**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Ce serveur sera automatiquement disponible pour l’agent de tap `developer` au prochain démarrage.

## Outils du serveur core

### Planification par un plugin

Il n’y a pas d’outil MCP `plan` appelable par le modèle. Les tâches ciblées s’exécutent directement. Le plan vient d’un plugin comme
Besydr, qui modifie le plan qu’octomind garde pour la session. Utilisez cette commande de session pour voir la
liste courante :

```text
/plan
```

### `recall` : récupérer les blocs de compression archivés

`recall` n’est annoncé que lorsque l’attention de compression ou sa couche de gouvernance est activée. Il accepte `ids`, un tableau
d’un ou deux identifiants de session comme `block17` (ou les anciens ID `b:<hex>`) cités par des unités compressées `<folded_state>`,
les cherche dans l’archive de la session courante et renvoie leurs libellés de rôle et leur texte d’origine (espaces de
bord retirés). Les ID inconnus et
les sessions sans archive renvoient des erreurs ; des rappels plus gros demandent un autre appel. Copiez un ID réel de votre résumé dans
cette charge :

```json
{"ids": ["block17"]}
```

L’ID montré illustre le format ; remplacez-le par un ID de bloc cité dans votre propre session.

## Outils du serveur orchestration

### `context` : chercher dans la conversation derrière une délégation

Un agent démarré par `tap run` dans le même espace de travail peut chercher dans ce qu’ont vu les agents au-dessus de lui : vos décisions antérieures,
les échanges de l’assistant et des preuves choisies. Passez `query` et éventuellement `scope` (`ancestors`, `parent` ou `root`)
et `limit` (5 par défaut, 12 au maximum). Les résultats comprennent un libellé de source, la profondeur de l’ancêtre, une référence et
l’extrait exact. Vérifiez les indicateurs de couverture lexicale et sémantique avant de tenir un résultat vide pour concluant.

La recherche ne voit la conversation de chaque ancêtre que jusqu’au moment où il a lancé l’exécution. Reprendre une exécution conserve cette
limite. Utilisez `tap send` pour envoyer de nouvelles instructions à un agent en cours. Utilisez `recall` avec un ID de bloc de compression pour
récupérer la matière archivée exacte de la session courante.

Si le parent annule et retire un tour, la recherche chez les ancêtres l’exclut, y compris pour les autorisations déjà accordées.

### Outil `tap` : lancer des agents depuis des taps

Déléguer du travail à un agent installé par un tap (par exemple `developer`). Chaque agent apporte son propre prompt système,
ses préférences de modèle et sa trousse d’outils MCP. Utilisez `tap` pour confier une tâche ciblée, suivre ce qui tourne et arrêter une
exécution. L’environnement d’exécution fait correspondre le prompt à un agent. L’appelant peut aussi en nommer un avec `role`.

Un agent qui déclare la capacité `orchestration` peut aussi démarrer des copies de lui-même : `role` à son propre nom, ou aucun `role` quand il n’atteint aucun autre agent. Chaque copie est une session neuve du même agent, sans mémoire de la conversation de l’appelant. Plusieurs copies en écriture peuvent tourner en même temps pour des parties indépendantes, chacune sur ses propres fichiers. Une copie ne peut pas en démarrer d’autres ; son `run` renvoie une erreur lui disant de faire sa part elle-même.

**Paramètres :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `action` | chaîne, obligatoire | `run`, `create`, `persist`, `unpersist`, `list`, `stop`, `send`, `capability`, `workflow` |
| `prompt` | chaîne | Tâche pour `run` (l’exécution la fait correspondre à un agent), message utilisateur pour `send`, ou intention de capacité pour `capability`. Obligatoire pour ces actions. |
| `role` | chaîne | Agent à démarrer sans correspondance pour un nouveau `run` : un nom d’agent (`developer`) parmi ceux que l’appelant peut atteindre. Optionnel. Ignoré à la reprise avec `session`. Pour `persist` et `unpersist` : le tag renvoyé par `create`. |
| `readonly` | booléen | Avec `run`, `true` démarre l’enfant dans une session en lecture seule : seuls les outils dont l’annotation MCP `readOnlyHint` est vraie sont proposés et peuvent tourner, l’enfant n’a donc ni shell ni délégation. Optionnel, `false` par défaut. Une exécution garde son mode de départ : `true` avec `session` sur une exécution démarrée en écriture est une erreur. |
| `session` | chaîne | ID d’exécution (par exemple `tap-developer-red-door`). Obligatoire pour `stop` et `send`. Pour `run`, donnez-le pour reprendre une exécution existante au lieu d’en démarrer une. |
| `workdir` | chaîne | Répertoire de travail du rôle. Optionnel : par défaut le cwd courant de la session parente. |
| `name` | chaîne | Slug en minuscules qui nomme le rôle pour `create` ; nom du workflow pour `workflow`. |
| `description`, `system` | chaînes | Obligatoires pour `create` : une description d’une ligne et le prompt système. |
| `model` | chaîne | Optionnel. Pour `create`, fixe le modèle par défaut du rôle ; omettez-le pour hériter du modèle configuré. Pour `run`, remplace le modèle d’une session enfant neuve ou reprise sans changer le rôle. Omettez-le à la reprise pour garder le modèle enregistré. |
| `effort` | chaîne | Optionnel, `run` seulement : `none`, `low`, `medium`, `high`, `xhigh` ou `max`. Remplace l’effort de raisonnement d’une session enfant neuve ou reprise. Omettez-le pour le niveau configuré du rôle ; une exécution reprise garde le niveau de départ. |
| `tools` | tableau de chaînes | Noms d’outils optionnels pour `create`. `tools` omis signifie aucun outil. Chaque nom doit être un outil que le créateur peut appeler à ce moment ; les outils des serveurs orchestration, runtime et local, ainsi que `code`, `search_tools` et `context`, ne peuvent pas être accordés. |
| `input` | chaîne | Texte d’entrée de `workflow` (obligatoire avec `name`). |

| Action | Description |
|--------|-------------|
| `create` | Définir un spécialiste privé pour la session courante et renvoyer son tag, `<namespace>:<name>`. Un rôle de base de tap crée dans son propre espace de noms ; un rôle de configuration local crée dans `personal`. Les variantes, copies et exécutions en lecture seule ne peuvent ni créer, ni enregistrer, ni supprimer de rôles. Recréer le même nom dans la session remplace la définition. |
| `persist` | Enregistrer dans le tap personnel un rôle créé dans cette session, sans demande d’approbation (comme `mcp persist`). Passez le tag renvoyé par `create` en `role`. Réenregistrer écrase l’ancien. Les sessions suivantes le trouvent : `run` peut le faire correspondre et `role` le nommer. Refusé quand un autre tap fournit ce tag, quand le tag est un alias, ou quand un fichier placé à la main dans le tap personnel porte ce nom. |
| `unpersist` | Supprimer du tap personnel un rôle enregistré par `persist`. Passez son tag en `role`. Seuls les rôles de l’espace de noms de l’appelant peuvent l’être ; les fichiers placés à la main sont laissés. |
| `run` | Faire correspondre `prompt` à un agent et le lancer en arrière-plan (ou reprendre une exécution par `session`, qui réutilise le rôle d’origine sans correspondance). Avec `role`, démarrer cet agent sans correspondance. Renvoie aussitôt `{id, role, title, workdir, message}` et injecte la réponse plus tard. Si aucun agent ne correspond, ne démarre rien et renvoie une erreur listant les plus proches. Voir [Correspondance des agents](#correspondance-des-agents). Reprendre une exécution encore sur un tour précédent est refusé avec une erreur d’occupation ; utilisez `send` pour mettre une suite en file pendant qu’elle tourne. |
| `send` | Mettre en file un prompt utilisateur pour un agent en cours de cette session. Retourne aussitôt ; l’enfant traite les prompts dans l’ordre aux tours suivants, en gardant sa conversation et son travail. Exige `session` et `prompt` non vides. Les exécutions terminées doivent être reprises avec `run` ; les workflows n’acceptent pas de prompts. Une file pleine ou une exécution qui ferme sa saisie renvoient une erreur. |
| `list` | Montrer toutes les exécutions de la session : id, rôle, workdir, statut (`running` / `done` / `failed` / `cancelled`), heure de début. |
| `stop` | Annuler un rôle en cours par son id. L’exécution s’arrête à son prochain point de contrôle. |
| `capability` | Activer les capacités (ensembles d’outils) qui correspondent au prompt, comme cela se fait automatiquement pour vos propres messages. |
| `workflow` | Lancer en arrière-plan un workflow de tap installé (`name` + `input`) ; la sortie de la dernière étape est injectée plus tard. Sans `name`, liste les workflows installés. `stop` avec l’id renvoyé l’annule. |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

Remplacez les ID de session d’exemple par ceux que renvoient `run` ou `list`.

#### Correspondance des agents

Les candidats sont les agents que l’appelant peut atteindre. Un agent de base avec la capacité `orchestration` atteint les variantes de son espace de noms. Son en-tête `# Uses:` ajoute des agents : une liste séparée par des virgules de `<namespace>`, `<namespace>:<variant>` ou `*` pour tous les autres
agents, variantes comprises. L’en-tête n’est lu que sur un agent de base ; une variante n’atteint que des copies d’elle-même. Un agent qui a cet en-tête déclare la capacité `orchestration` ; dans le tap communautaire, `assistant` a `# Uses: *` et les autres agents listent ceux qui prennent une partie de leur travail. Lisez l’en-tête `# Uses:` de l’appelant pour ses relais actuels. Un agent doté de cet en-tête ne démarre une copie de lui-même qu’avec `role` à son propre nom ; une exécution sans `role` ne choisit jamais l’appelant. Un appelant qui n’est pas un agent de tap, comme un rôle de votre configuration locale, atteint tous les agents installés.
La correspondance automatique utilise les similarités cosinus du modèle d’embeddings local :

1. Noter le titre et la description de chaque agent atteignable. Le gagnant a besoin d’un score d’au moins 0,70 et d’une avance d’au moins 0,08 sur le deuxième atteignable.
2. Si aucun en-tête ne gagne, renoter chaque agent du catalogue : 30 % du score d’en-tête plus 70 % de la meilleure correspondance avec le titre et la description d’une compétence qu’il possède. Garder le score d’en-tête pour un agent sans compétences propres. Ne démarrer un agent que s’il est atteignable, note au moins 0,62 et devance d’au moins 0,06 tous les autres agents du catalogue, y compris les non atteignables. Un plugin ne peut ni remplacer le résultat ni annuler une abstention.

Le routage ne compare que des métadonnées ; il ne charge aucune compétence. Si rien ne correspond, `run` ne démarre rien et liste jusqu’à cinq en-têtes atteignables les plus proches pour diagnostic. Quand l’utilisateur ou les instructions de l’appelant désignent un rôle exact, passez-le directement, même après une absence de correspondance. Le nom n’a pas à figurer dans les suggestions ; Tap vérifie l’accessibilité. Ne devinez pas un rôle pour forcer un relais. Un `role` hors de la portée de l’appelant est refusé avec une erreur qui liste les noms qu’il peut passer. Un
appelant qui n’atteint aucun agent reçoit `No agent matches this task. Do it with the tools you have, or report that it is
outside what you can do.`

**Cycle de vie.** Les exécutions de tap vivent le temps de la session parente. Quand elle se termine, toutes les exécutions en cours
sont annulées. Le manifeste du rôle sur le disque n’est pas touché.

**Non interactif.** Les exécutions de tap tournent en mode non interactif, les espaces réservés `{{INPUT:KEY}}` / `{{ENV:KEY}}` qui
demanderaient normalement une saisie sur stdin renvoient donc une erreur structurée. Résolvez les espaces réservés interactifs et fournissez les
variables d’environnement requises avant de déléguer :

```bash
octomind run developer
```

Les autres outils d’orchestration sont [`schedule`](#outil-schedule--messages-et-appels-doutils-planifiés) et `monitor`. `monitor` lance une
commande à flux d’événements, borne et regroupe les injections de sortie, et s’examine par `/status monitors`.

Les planifications (`schedule1-2`), les moniteurs (`monitor2`) et les manifestes de compétences approuvées (`manifest3`) sont nommés au sein de leur
session. Une session enregistrée réserve un espace de noms de planification à son ouverture : sa deuxième planification peut s’appeler `schedule1-2`.
La reprise garde les ID de planification existants et ouvre un nouvel espace de noms pour les nouvelles entrées. Une tâche MCP native en arrière-plan comme
`job1-2` utilise un numéro de processus et un numéro de tâche ; arrêtez-la depuis la session qui l’a lancée. Les liens de ressources fournis par un
serveur gardent leur URI d’origine.

### Outil `schedule` : messages et appels d’outils planifiés

L’outil MCP `schedule` de l’agent planifie soit un message à injecter plus tard, soit un appel direct d’outil MCP dans la session
courante, à un moment précis ou à la prochaine inactivité. La commande slash utilisateur
[`/schedule`](../reference/02-session-commands.fr.md#schedule-subcommand-args) reste réservée aux messages.

**Paramètres :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `command` | chaîne, obligatoire | `"add"`, `"list"`, `"remove"`, `"edit"` |
| `message` | chaîne, exactement une charge pour `add` | texte exact injecté comme message utilisateur au déclenchement ; exclusif avec `tool_call` |
| `tool_call` | objet, exactement une charge pour `add` | `{"name":"tool_name","arguments":{...}}` ; lance directement un outil MCP activé, sans tour du modèle parent |
| `when` | chaîne, optionnel pour `add` | quand déclencher. Vaut `"idle"` quand `when` et `every` sont tous deux omis. |
| `every` | chaîne, optionnel | intervalle de répétition : l’entrée se replanifie après chaque déclenchement jusqu’à son retrait |

**Formats de `when`** (fuseau local) :

- `"idle"` : la prochaine fois que la session devient inactive (aucun tap ni job en arrière-plan en cours)
- `"now"` (au prochain tic du planificateur)
- relatif : `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`
- heure du jour : `"15:30"`, `"3:30pm"`, `"9am"` (les heures passées se déclenchent demain)
- exact : `"2030-03-22 15:30"`

**Format de `every`** (omettre pour un déclenchement unique) :

- `"idle"` : à chaque passage à l’inactivité (avec `when="idle"` ou omis)
- même syntaxe que `when` relatif sans le préfixe `in` : `"10m"`, `"1h"`, `"1h30m"`
- passez `"none"` (ou `"off"`) à `edit` pour effacer un intervalle existant

| Commande | Paramètres obligatoires | Description |
|---------|----------------|-------------|
| `add` | exactement `message` ou `tool_call` | Planifier un message ou un appel d’outil. `when` vaut `"idle"` par défaut. `description` et `every` optionnels. |
| `list` | -- | Montrer les entrées en attente avec leurs charges et le compte à rebours |
| `remove` | `id` | Annuler les déclenchements futurs par ID, pas le travail déjà lancé |
| `edit` | `id` | Mettre à jour `when`, `description` ou `every` ; fournir `message` ou `tool_call` remplace toute la charge (jamais de fusion d’arguments). Au plus une charge. Modifiez `when` pour passer d’un déclenchement programmé à un déclenchement sur inactivité ou inversement, sans changer d’identifiant. |

- D’un déclenchement programmé unique à la prochaine période d’inactivité — `/schedule edit <id> when="idle"`
- D’un déclenchement périodique à chaque début d’inactivité — `/schedule edit <id> when="idle" every="idle"`
- De chaque début d’inactivité à un rappel toutes les 10 minutes — `/schedule edit <id> when="in 10m" every="10m"`

Si l’entrée se répète, adaptez `every` au nouveau mode ou utilisez `every="none"` pour arrêter la répétition. Si l’intervalle est incompatible, l’entrée reste inchangée.

Les entrées uniques se déclenchent une fois puis sont retirées ; les répétées (avec `every`) se replanifient après chaque déclenchement.
Les entrées d’inactivité ne se déclenchent que lorsque la boucle de réponse est inactive ET qu’aucune exécution de tap ni job shell détaché
ne tourne, les messages ne peuvent donc pas interrompre le travail en cours. Les planifications sont enregistrées dans le journal de session et restaurées à la
reprise ; elles ne se déclenchent pas tant que le processus est arrêté.

Les appels d’outils directs doivent être disponibles dans la session à la planification comme au déclenchement. Planifier ne contourne pas les permissions
ni les garde-fous normaux : ils s’appliquent au déclenchement. Les appels utilisent le répertoire de travail capturé à la planification, et
les résultats et erreurs arrivent dans la boîte de réception de la session. Les planifications sont liées à la session, ce n’est pas un cron système. Un appel d’outil répété saute
des tics tant que la même planification est occupée, au lieu de chevaucher ou d’empiler des exécutions ; une exécution `tap` lancée compte comme
occupée jusqu’à sa fin. Retirer une planification n’arrête que les déclenchements futurs ; utilisez `tap(action="stop", session="<run-id>")`
pour annuler une exécution déjà lancée.

Pour un minuteur répété, donnez à la fois `when` et `every` ; un intervalle seul est refusé. Donnez aux messages répétés une condition
d’arrêt. Appelez `schedule` :

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

Quand `tap` est activé, planifiez directement une exécution d’agent avec les arguments `tap` ordinaires placés sous
`tool_call.arguments` : il n’y a pas de champs de planification propres à tap :

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

Utilisez plutôt `message` quand l’agent parent doit interpréter la tâche avec le contexte de la conversation avant de choisir des outils.

### `monitor` : flux d’événements de longue durée

L’outil d’orchestration `monitor` a les actions `start`, `list` et `stop`. `start` exige une `command` en ligne et
accepte en option `description`, `working_directory`, `flush_interval_seconds`, `max_batch_bytes`, `timeout_ms` et
`persistent`. La commande tourne une fois par `sh -c` ; stdout est livré à la boîte de réception de la session en lots regroupés
et bornés, stderr sert au diagnostic, et une sortie inattendue est injectée une fois. Les moniteurs appartiennent à la session, ne sont jamais
redémarrés automatiquement et s’arrêtent sur un `stop` explicite ou au nettoyage de la session.

| Option du moniteur | Défaut | Plage acceptée / signification |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | `5` à `3600` secondes entre deux livraisons |
| `max_batch_bytes` | `65536` | `1024` à `1048576` octets conservés par lot |
| `timeout_ms` | `600000` | durée de vie de `1000` à `86400000` ms |
| `persistent` | `false` | Ignorer l’échéance jusqu’à l’arrêt ou au nettoyage de la session |

Un moniteur vit 600000 ms par défaut. `persistent = true` retire cette échéance, mais le nettoyage de la session l’arrête quand même.
Pour un fichier journal existant, appelez `monitor` (exige `sh` et `tail`) :

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

Utilisez l’ID renvoyé pour l’arrêter :

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Outils du serveur runtime

Utilisez ces outils pour ajouter des serveurs ou activer des compétences et des capacités pendant une session.

### `mcp` : gestion dynamique des serveurs MCP

Gérer les serveurs MCP à l’exécution sans modifier la configuration.

**Paramètres :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `action` | chaîne, obligatoire | `"list"`, `"add"`, `"enable"`, `"disable"`, `"remove"`, `"persist"`, `"unpersist"` |

| Action | Description |
|--------|-------------|
| `list` | Montrer tous les serveurs avec leur état et leur persistance |
| `add` | Enregistrer un nouveau serveur (sans le connecter) |
| `enable` | Connecter un serveur enregistré et activer ses outils. Accepte un tableau `tools` optionnel pour un filtre propre à cette activation (remplace le filtre enregistré ; vide ou omis = tous les outils annoncés). Sur un serveur déjà activé, les outils nouvellement retenus s’ajoutent à ceux qu’il expose. |
| `disable` | Désactiver les outils du serveur (la configuration reste) |
| `remove` | Désenregistrer complètement |
| `persist` | Enregistrer la configuration dans le répertoire de configuration. Si le serveur est activé, le lie au rôle courant ; sinon efface `auto_bind` (le fichier persiste sans chargement automatique). |
| `unpersist` | Supprimer le fichier de configuration persisté |

**Paramètres d’add :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `name` | chaîne | Nom unique du serveur |
| `server_type` | chaîne | `"stdio"` ou `"http"` |
| `command` | chaîne | Exécutable (stdio) |
| `args` | tableau | Arguments (stdio) |
| `url` | chaîne | Point de terminaison (http) |
| `timeout_seconds` | nombre | Délai par opération ; la progression d’un appel d’outil réinitialise cette échéance d’inactivité, suspendue pendant que vous répondez à une question du serveur (défaut : 30) |
| `tools` | tableau | Filtre d’outils (vide = tous, accepte les jokers comme `"github_*"`). Aussi accepté par `enable` pour un filtre propre à l’activation. |

Pour un serveur MCP HTTP local déjà à l’écoute sur ce point, appelez `mcp` à la suite :

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill` : gestion des compétences des taps

Gérer les compétences locales, de tap, d’Agent Plugin et MCP. Le catalogue manuel comprend les compétences de tap de tous les espaces de noms d’agents installés. Utilisez le `namespace/name` listé pour une compétence d’un autre espace de noms. Cela charge les instructions seulement : ni capacités, ni ressources jointes, ni validateurs. L’activation automatique et le préchargement au démarrage restent limités au propriétaire.

**Paramètres :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `action` | chaîne, obligatoire | `"list"`, `"use"`, `"forget"` |
| `name` | chaîne | Nom de compétence nu, référence de tap d’un autre espace de noms (`namespace/name`) ou référence de compétence MCP qualifiée par le serveur (obligatoire pour `use` et pour oublier une compétence locale ou de tap) |
| `resource` | chaîne | URI de fichier annexe pour le `use` d’une compétence MCP |
| `manifest` | chaîne | Identifiant de manifeste du `use` d’une compétence MCP, obligatoire pour les fichiers annexes |
| `pattern` | chaîne | Filtre par sous-chaîne (pour `list`) |
| `offset` | entier | Décalage de pagination (défaut : 0) |
| `limit` | entier | Nombre maximal de résultats (défaut : 20) |

Appelez `skill` pour lister, activer puis oublier une compétence installée. Depuis l’extérieur de `developer`, par exemple :

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

L’activation injecte des instructions ; l’oubli retire l’entrée active et laisse la compression automatique suivante nettoyer
son ancien contenu.

Pour les Skills over MCP (SEP-2640), `list` comprend les compétences des serveurs connectés activés pour la session. Passez la
référence qualifiée par le serveur, par exemple `docs:skill://release/SKILL.md`, à `use`. Octomind demande à l’utilisateur d’approuver
la compétence et renvoie ses instructions vérifiées en sortie d’outil. Pour lire un fichier annexe, appelez `use` avec le même
`name`, l’URI du fichier en `resource` et l’identifiant `manifest` renvoyé. Les compétences MCP exigent un manifeste statique et
une session capable de répondre à une élicitation. Les permissions d’outils existantes de la session s’appliquent.

**Ressources de compétences :** une compétence peut inclure des sous-répertoires `scripts/`, `references/` et `assets/`. À son activation, un
catalogue de ressources avec des chemins absolus est fourni pour les activations locales et dans l’espace de noms du propriétaire.

> **Note :** la commande `/skill` et les préchargements au démarrage chargent des compétences sans appel d’outil par le modèle.

Pour charger de force une compétence installée au démarrage de la session, utilisez son nom exact :

```bash
OCTOMIND_SKILLS=code-review octomind run
```

Remplacez `code-review` par un nom installé ; plusieurs noms se séparent par des virgules.

### `capability` : découvrir et activer des ensembles par domaine

Activer à la demande des ensembles de serveurs MCP (« capacités »). Les capacités sont des groupes de serveurs MCP et de filtres
d’outils définis en TOML et distribués par les taps (`<tap>/capabilities/<name>/<provider>.toml`).

**Paramètres :**

| Paramètre | Type / obligation | Signification |
|-----------|--------------------|---------|
| `action` | chaîne, obligatoire | `"list"`, `"discover"`, `"enable"`, `"disable"` |
| `name` | chaîne | Nom de la capacité (obligatoire pour `enable` et `disable`) |
| `intent` | chaîne | Intention en texte libre pour `discover` (par exemple `"I need to query a database"`) |

| Action | Description |
|--------|-------------|
| `list` | Montrer chaque capacité installée avec une marque pour les actives |
| `discover` | Recherche sémantique par intention : capacités au cosinus supérieur à 0,2, les 5 premières renvoyées |
| `enable` | Enregistrer et connecter les serveurs MCP d’une capacité (filtrée par domaine, voir ci-dessous) |
| `disable` | Déconnecter les outils d’une capacité (avec compte de références, voir ci-dessous) |

Remplacez `database-postgres` par un nom installé renvoyé par `list` :

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` exige le modèle d’embeddings.** La découverte sémantique encode votre intention avec le modèle d’embeddings local
(muvon/octomind-embed). S’il n’est pas encore initialisé, `discover` renvoie une erreur au lieu de se dégrader : attendez un
instant après le démarrage et réessayez. Les résultats sont filtrés au score cosinus > 0,2 et limités aux 5 premiers.

**`enable` est filtrée par domaine.** Une capacité dont le manifeste la lie à des domaines précis ne peut être activée que si le
domaine courant de la session correspond ; activer une capacité liée à d’autres domaines est refusé avec une erreur. Les capacités sans
liste `domains` sont universelles et s’activent partout.

**`disable` compte les références.** Quand plusieurs capacités actives (ou la configuration statique d’un rôle) référencent le même
serveur MCP, désactiver une capacité ne retire que *ses* outils : le serveur continue pour ses autres
consommateurs. Le processus n’est arrêté que s’il s’agissait du dernier référent et qu’aucune configuration statique de rôle ne
le possède.

**Activation automatique.** Les capacités s’activent aussi avant chaque appel d’API quand le message de l’utilisateur correspond fortement aux
déclencheurs rédigés à la main d’une capacité (correspondance sémantique par embeddings locaux, sans LLM dans la boucle). L’activation utilise un
seuil de similarité de 0,68 avec une marge d’abstention de 0,05 en cas d’égalité et considère les 3 meilleurs scores de déclencheurs ; l’ensemble actif n’est
borné par une éviction LRU (plafond souple de 4) que si `mcp.code_mode = false`. Voir [Efficacité en
tokens](16-token-efficiency.fr.md#activation-automatique-déterministe) pour l’algorithme complet. En mode code, quand les outils d’une capacité
correspondante sont déjà appelables sur les serveurs externes configurés du rôle, l’exécution saute l’activation.
Appelez ces outils dans un script ; une marque de capacité inactive ne signifie pas que ses outils sont indisponibles.

**Forçage au démarrage.** Utilisez `OCTOMIND_CAPABILITIES` pour activer de force au démarrage une liste de capacités séparées par des virgules.
Chaque valeur doit être le répertoire ou nom exact de la capacité installée ; cette voie ne fait ni découverte
sémantique, ni expansion d’alias, ni correspondance floue. Les capacités forcées restent filtrées par domaine et environnement. Pour une
capacité installée nommée `database-postgres` :

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## Appeler des outils externes depuis des scripts (outil `code`)

Au lieu d’un appel d’outil JSON par étape, le modèle peut écrire un court script qui appelle les outils de vos serveurs MCP
externes (`stdio` ou `http`), y compris ceux ajoutés à l’exécution avec l’outil `mcp` ou une capacité. L’outil `code`
exécute le script et ne renvoie que ce que le script affiche ou retourne. L’outil `code` fait partie du serveur intégré
`core`.

**Ce qui est envoyé au modèle.** Les outils intégrés (`recall`, `tap`, `mcp`, ...) sont envoyés comme d’habitude, plus `code`. Les outils externes ne sont
pas envoyés comme définitions. La description de `code` liste chacun sur une ligne : comment l’appeler,
`server.tool({arg: type, ...})` avec les champs des objets imbriqués et des éléments de liste écrits en entier, puis les premières phrases
de sa description. Le texte dit aussi pourquoi un script doit contenir plusieurs appels : chaque appel de `code` renvoie
la conversation. Dans un script, `help("server")` et
`help("server.tool")` affichent à la demande les descriptions complètes. Si aucun outil externe n’est listé (aucun connecté, ou tous gardés
comme définitions), `code` n’est pas envoyé.

Quand la liste serait plus longue qu’un résultat d’outil ne peut l’être (`mcp_response_tokens_threshold`, 20 000 tokens par défaut),
elle n’est pas envoyée à chaque requête. La description de `code` nomme alors chaque serveur avec son nombre d’outils, et un
second outil intégré, `search_tools`, l’accompagne. À partir de ce qu’un outil doit faire, dans les mots du modèle ou par son nom,
il affiche les cinq outils qui correspondent le mieux, prêts à appeler dans le script suivant ; `help("server")` dans un script liste aussi les
outils d’un serveur. La correspondance fusionne deux classements par fusion de rangs réciproques : BM25 sur le serveur, le nom,
la description et les noms d’arguments de chaque outil, qui trouve les mots exacts que tape un modèle, et la similarité cosinus des embeddings du
modèle local d’octomind, qui trouve un outil décrit autrement (« supprimer un fichier » pour `delete_path`).
Seuls les outils du rôle sont listés et cherchés. Comme `code`, `search_tools` accompagne le mode code quels que soient les outils accordés au
rôle, et n’est pas envoyé tant que toute la liste tient.

Chaque appel d’un outil listé passe par un script. Un modèle peut encore écrire un tel appel comme un outil à part, par le
nom listé (`server.tool`) ou le nom propre de l’outil ; octomind en fait l’appel `code` voulu,
`return await server.tool({...})`, avant qu’il soit montré ou exécuté. Un texte qui écrit un nombre, un booléen, null, une liste ou un
objet est d’abord lu selon le type que lui donne le schéma de l’outil, car le modèle a écrit l’appel sans le schéma ; le contrôle de types
répond à ce qui ne colle toujours pas. Un appel qui nomme un serveur au lieu d’un outil devient `help("server")`, qui liste les
outils du serveur. La première fois qu’un outil est appelé ainsi, le modèle reçoit aussi sa description complète, et
à nouveau après qu’une compaction l’a retirée.

**Exemple.** Lire deux fichiers en parallèle, puis remplacer un fichier de configuration par un texte multiligne écrit dans le script :

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

Le serveur `files` et ses outils représentent ce qu’exposent vos serveurs. L’appel `code` prend un paramètre, `script` ;
il n’a pas de second paramètre pour du texte.

**Règles des scripts.**
- TypeScript ; du JavaScript simple est valide. `await` et `return` au premier niveau fonctionnent.
- Tout ce dont le script a besoin y est écrit. Un texte long ou multiligne (contenu de fichier, patchs) est un gabarit littéral,
  `` `...` ``, avec une apostrophe inverse et `${` échappés à l’intérieur, comme tout littéral TypeScript.
- `await server.tool({...})` donne la sortie texte de l’outil. Un outil qui déclare un `outputSchema` MCP donne à la place
  son résultat structuré, typé d’après ce schéma ; la liste montre le type après `->`. Un outil en échec lève une
  `Error`, tout comme un outil qui déclare un schéma de sortie mais ne renvoie aucun résultat structuré. Un appel d’un tel outil
  que son serveur fait encore tourner en arrière-plan lève une erreur nommant le job, faute de valeur pour l’instant (voir
  [Appels d’outils de longue durée](#appels-doutils-de-longue-durée)). `help` liste les champs d’un résultat dont le schéma les décrit.
- La valeur de la dernière expression, ou de `return`, est le résultat. `print(...)` y ajoute des lignes. Le texte est montré tel
  quel et toute autre valeur en JSON, à une exception : une liste de textes dont au moins un tient sur plusieurs lignes (les fichiers lus par un
  `Promise.all`) est montrée texte par texte, chacun sous une ligne qui indique sa place, comme `── 2 of 5 ──`.
- `Promise.all` lance des appels en même temps. `sleep(ms)` attend.
- Aucun import, fichier, accès réseau ou processus. Les outils sont la seule issue.
- Limites : 256 MB de mémoire de script, 1 MB de texte affiché et retourné, une heure au total. Un script qui calcule
  10 secondes sans appeler d’outil, dormir ni finir est arrêté.

**Contrôles avant l’exécution d’un script.** Le script est contrôlé en mode strict par le compilateur TypeScript (version 6.0.3). Le
compilateur est intégré au binaire d’Octomind et tourne dans un moteur QuickJS intégré, Node.js n’est donc pas nécessaire. Un outil
inconnu, un argument erroné ou manquant, un `await` oublié ou un résultat texte utilisé comme liste refusent tout le script, sans
appeler aucun outil. Juste avant chaque appel, les arguments sont revérifiés contre le schéma JSON de l’outil. Cela attrape les
valeurs typées `any` et la confusion entier/nombre.

Chaque appel fait par un script passe les mêmes garde-fous et le même contrôle de plugin `tool.before` qu’un appel direct ; les scripts ne tournent que
dans une session, où vivent ces contrôles. Si un script échoue à mi-chemin, l’erreur dit quels appels d’outils ont eu lieu. Le plugin
voit la conversation telle qu’au début du tour et marque un tel appel avec `script_call_id`, l’id de
l’appel `code`. Les notes ou le changement de plan qu’il renvoie pour un tel appel s’appliquent à la fin du tour.

**Ce que le reste de la session voit d’un script.** Le résultat de `code` garde une trace de chaque appel du script : l’outil,
ses arguments, s’il a échoué ou été refusé, et sa sortie. La sortie d’une lecture n’est gardée que si le script
l’a affichée, car le modèle n’a jamais vu le reste. Grâce à cela :
- le terminal montre une ligne par appel sous l’appel `code` (`▸ server.tool(arguments) ✓`) ;
- la compaction traite un fichier qu’un script a lu et affiché, ou modifié, comme un fichier que le modèle a lu ou modifié directement ;
- l’événement de plugin `tool.after` liste chaque appel sous son appel `code` dans `script_calls`. Un plugin ne peut remplacer que la
  sortie de l’appel `code` : c’est le script, pas le modèle, qui a lu le résultat de chaque appel.

Les clients WebSocket, JSONL et ACP reçoivent chaque appel à mesure : une trame `tool_use` quand le script le lance et une
trame `tool_result` avec la sortie complète à sa fin, comme un appel direct. Son `tool_id` est `<code call id>:<n>`, `n`
comptant les appels dans l’ordre de lancement par le script, un client peut donc le montrer sous son appel `code`.

Un serveur est informé des appels d’un script : octomind envoie `script: true` dans le contexte de session d’un tel appel
(`experimental.session` dans les capacités du client). Le résultat de cet appel va au script, et le modèle ne voit que
ce que le script affiche. `octofs` s’en sert : un fichier consulté par un script n’est pas compté comme vu par le modèle, la
consultation ultérieure du modèle est donc complète. Tout le reste est identique pour un script, y compris les identifiants de ligne qu’`octofs` met sur les lignes
numérotées de fichiers dans la sortie shell (`grep -n`, `nl -ba`) : un script qui affiche ces lignes donne au modèle des identifiants avec lesquels il peut
modifier.

**Désactiver le mode code (`code_mode`).** `[mcp] code_mode` (défaut `true`) s’applique à toutes les sessions : la principale,
les agents, les couches et les workflows. Activé, chaque outil externe est atteint par des scripts, et `code` est présent dès que la
session a un outil externe, quoi que disent les serveurs du rôle et `allowed_tools` ; `allowed_tools` décide toujours quels
outils externes la liste montre. Deux outils d’un serveur dont les noms de script entrent en collision : le second est numéroté
(`get_item_2`). Désactivé, chaque outil est envoyé au modèle comme définition simple et il n’y a pas d’outil `code`.

```toml
[mcp]
code_mode = false
```

**Limites connues.**
- Le premier script d’un processus attend environ une seconde le chargement du compilateur. Le chargement commence en arrière-plan dès
  qu’une requête propose l’outil `code`.

Le compilateur intégré se reconstruit avec `assets/typescript/vendor.sh` (version épinglée, somme de contrôle vérifiée), qui écrit
les fichiers à côté.

## Appels d’outils de longue durée

Un appel à un serveur MCP, un outil de projet ou `code` peut durer plus longtemps que son tour ne devrait attendre. `[mcp]`
`async_yield_seconds` (défaut `0`, désactivé) est la durée qu’un appel peut prendre avant que le tour reçoive une réponse sans lui. L’appel
n’est ni relancé ni écourté : il continue où il en était, comme job de la session (listé par `/status`,
arrêté par `monitor` comme tout job), et son résultat atteint le modèle à la fin.

Les jobs n’ont pas de limite de temps. Tant qu’un job tourne, le modèle reçoit un bref point d’état avec la dernière sortie après environ 3, 9, 21
et 45 minutes, chaque pause deux fois plus longue, et décide si le job a toujours un sens. Les jobs dus à peu près en même temps
partagent un même point.

L’appel garde sa place dans l’ordre du tour à travers ce passage de relais : une écriture ultérieure attend une écriture passée en arrière-plan, et une
lecture n’en observe pas.

Le relais lui-même est identique pour tous les fournisseurs : seul diffère ce que l’on dit au modèle de l’appel en cours. Le
réglage est désactivé par défaut ; pour l’activer :

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

Un serveur peut aussi répondre à un appel par une tâche (un travail qu’il continue lui-même) au lieu d’un résultat terminé. Une telle
tâche tourne de la même façon comme job de la session, même avec `async_yield_seconds` à `0` : le résultat de l’appel nomme le
job, et le résultat de la tâche atteint le modèle à sa fin.

Ce que l’on dit au modèle dépend de son fournisseur.

**Un modèle qui prend nativement des résultats d’outils asynchrones.** Seul un fournisseur qui déclare le modèle capable de cela sur ce
point de terminaison (l’API d’Anthropic le fait, par son API Models) reçoit la réponse telle que la définit
[Make tool calls async](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async) d’Anthropic :

- Le premier résultat de l’appel est court et dit que l’appel tourne toujours ; il est envoyé avec `tool_result_status: "running"`.
  Une requête ne propose l’outil `wait` que si elle propose aussi des outils et qu’aucun ne s’appelle déjà `wait` : l’API
  refuse les deux à la fois, l’outil `wait` d’un serveur garde donc son nom.
- `wait` est retenu tant qu’un appel tourne, jusqu’à ce qu’un résultat arrive, que l’utilisateur envoie un message, que le tour soit annulé ou que
  `timeout_seconds` expire, le premier des quatre. La retenue ne dépasse jamais `[mcp] async_max_wait_seconds` (défaut
  `600`). Un appel `wait` qui n’est pas seul dans sa réponse, ou qui ne trouve rien en cours, reçoit sa réponse aussitôt.
- Quand l’appel se termine, son issue est envoyée comme second résultat du même appel, avec `completed` ou `failed`. Son
  contenu est ce qu’a renvoyé l’outil, plafonné comme tout résultat d’outil.

**Tout autre modèle** reçoit un résultat ordinaire qui nomme le job et dit que la sortie arrivera comme message suivant.
Elle arrive, par la livraison du job : une fois, en texte.

Le relais couvre un appel `code` comme un seul bloc ; octomind ne passe jamais en arrière-plan les appels que fait le script à l’intérieur. Une tâche
serveur renvoyée à un tel appel tourne comme job de la session, comme pour un appel direct : l’appel donne le texte qui nomme
le job, le script continue, et l’issue de la tâche atteint le modèle à sa fin. Le résultat de `code` nomme chaque job
laissé en cours par ses appels, que le script ait affiché l’avis ou non. Un outil qui déclare un schéma de sortie
n’a alors pas de résultat structuré, son appel lève donc une erreur.

## Outils externes de système de fichiers

Octomind charge les schémas d’outils externes à la connexion. Ce dépôt ne définit pas les contrats de paramètres
d’`octofs` ni d’autres serveurs compagnons ; examinez votre serveur installé avant d’appeler ses outils :

```text
/mcp full
/status jobs
```

`/status jobs` montre aussi les jobs shell détachés découverts par les liens de ressources MCP. Voir [Outils
locaux](17-local-tools.fr.md) si vous voulez exposer vos propres scripts de projet.

## Surveillance de l’état

Les serveurs MCP sont surveillés automatiquement :

- contrôles d’état toutes les 120 secondes pour les serveurs externes (HTTP + stdio)
- les serveurs intégrés sont toujours considérés comme sains
- seuls les processus locaux redémarrables redémarrent automatiquement : les serveurs stdio. Les points HTTP sont vérifiés mais Octomind ne
  peut pas les redémarrer (la configuration HTTP n’a pas de commande de lancement).
- trois échecs de redémarrage consécutifs marquent un serveur en échec ; les tentatives sont espacées de 30 secondes
- un état terminal `Failed` est laissé tranquille par le moniteur ; il n’est plus sondé ni redémarré automatiquement
- utilisez `/mcp health` pour lancer aussitôt un contrôle sur les serveurs externes du rôle actif. Ce n’est pas en lecture seule : il
  applique les mêmes règles que le moniteur en arrière-plan, un serveur stdio mort est donc redémarré (sous le délai et la
  limite d’échecs ci-dessus), un serveur HTTP sans connexion vivante est reconnecté, et les serveurs `Failed` sont sautés

## Questions fréquentes

**Pourquoi un outil configuré manque-t-il ?** Vérifiez le rôle actif, le tag `auto_bind` exact, `server_refs` et les filtres d’outils. Un
serveur installé n’est pas forcément activé. Lancez :

```text
/role
/mcp list
/mcp full
/mcp health
```

**Pourquoi la découverte a-t-elle échoué ?** Attendez l’initialisation du modèle d’embeddings local, puis relancez `discover` ; `list` n’a
pas besoin de correspondance sémantique. Vérifiez les variables d’environnement manquantes si l’activation d’une capacité est refusée.

**Où sont les serveurs persistés ?** Dans le sous-répertoire `config/` du répertoire de données. Sous macOS/Linux, c’est par défaut
`~/.local/share/octomind/config/` ; sous Windows `%LOCALAPPDATA%/octomind/config/`. `OCTOMIND_DATA_DIR` déplace
cette arborescence. Les noms de rôles exacts comptent pour `auto_bind`.

## Références du code source

- [Outils intégrés et routage](../../src/mcp/tool_map.rs)
- [Configuration et valeurs par défaut MCP](../../src/config/mcp.rs)
- [Outils runtime](../../src/mcp/runtime/mod.rs)
- [Planifications et moniteurs](../../src/mcp/orchestration/mod.rs)
- [Cycle de vie des serveurs externes](../../src/mcp/health_monitor.rs)
- [Appels d’outils de longue durée](../../src/session/chat/response/async_calls.rs)

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Outils locaux](17-local-tools.fr.md)
