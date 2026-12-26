# Plugins : étendre la boucle de l’agent avec un programme séparé

Un plugin est un programme séparé qui reçoit un événement à chaque point fixe de la boucle de l’agent et répond par des effets
qu’Octomind applique. Ces points sont : le début d’une session, l’envoi d’un prompt par l’utilisateur, le moment où des outils vont s’exécuter, la fin d’un tour,
et ainsi de suite. Les effets sont : du texte à ajouter au contexte du modèle, une note pour le modèle, un appel d’outil à
refuser, un résultat à remplacer, un tour à prolonger, et quelques autres. Un plugin n’appelle jamais Octomind ; il ne fait que répondre. Cette
page s’adresse à ceux qui écrivent un plugin. Besydr, qui assure les contrôles d’achèvement, les plans et les leçons (voir
[Plugin Besydr](../usage/14-supervisor.fr.md)), est un plugin, et le seul qu’une nouvelle configuration liste.

Les types échangés sont dans `src/plugins/protocol.rs`. Chaque nom de champ de cette page vient de ce fichier.

## Comment ça marche

Octomind fait tourner la boucle de l’agent : il prend le prompt de l’utilisateur, interroge le modèle, exécute les outils que le modèle appelle et recommence jusqu’à ce que le modèle réponde sans appel d’outil. Une partie d’Octomind, l’hôte des plugins, se tient à côté de cette boucle. À des points fixes, la boucle dit à l’hôte ce qui vient de se passer. L’hôte l’envoie à chaque plugin sous forme d’événement, attend la réponse et remet les effets à la boucle. Le plugin ne fait que répondre ; il ne lance jamais de requête de lui-même.

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

Ce que montre le diagramme :

- Octomind démarre un plugin `stdio` comme processus enfant et lui parle par son entrée et sa sortie standard, un objet JSON par ligne. Octomind envoie des requêtes et le plugin envoie des réponses.
- L’entrée d’une nouvelle configuration, `besydr connect`, est un tel processus enfant. Il ne lit pas le protocole. Il se connecte au serveur Besydr partagé sur un socket local, démarre ce serveur quand personne n’écoute, et copie les lignes entre Octomind et le serveur dans les deux sens. Le serveur continue de tourner après la fin de ce processus Octomind et sert aussi d’autres processus Octomind.
- Un plugin `socket` est joint par un socket local et démarré par Octomind seulement quand rien n’y répond. Un plugin `http` reçoit chaque message en POST sur une URL. Les deux sont absents du diagramme. Voir [Types de connexion](#types-de-connexion).
- Avec plusieurs plugins, l’hôte les interroge l’un après l’autre, dans l’ordre de la liste `plugins`.

Le diagramme suivant suit un tour, du prompt de l’utilisateur à la réponse finale. Chaque flèche vers le plugin est un événement, et chaque flèche en pointillés en retour est sa réponse, qui contient des effets. Le texte de chaque réponse donne des exemples ; la liste complète par événement est dans [Événements](#événements).

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

Le dernier passage de la boucle n’a pas d’appel d’outil, il n’a donc ni `tool.before` ni `tool.after`. Après un `continue`, `turn.end` est renvoyé quand l’agent s’arrête à nouveau. Les événements absents du diagramme sont `compact.before`, `compact.after`, `subagent.start`, `subagent.end`, `command`, `status`, `judge` et, à la fin de la session, `session.end`.

## Déclarer un plugin

Un plugin est une entrée de la liste `plugins` de `config.toml`. Octomind refuse une entrée avec un champ qu’il ne connaît pas.

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| Champ | Type | Défaut | Signification |
|-------|------|---------|---------|
| `name` | chaîne | obligatoire | Nom unique, affiché dans les avis et les journaux. C’est aussi le nom du répertoire d’installation du plugin. |
| `type` | chaîne | obligatoire | `stdio`, `socket` ou `http`. |
| `command` | chaîne | aucun | Programme à démarrer. Obligatoire pour `stdio`. Pour `socket`, il n’est démarré que quand rien ne répond sur `path`. |
| `args` | liste de chaînes | `[]` | Arguments de `command`. |
| `path` | chaîne | aucun | Chemin du socket Unix. Obligatoire pour `socket`. |
| `url` | chaîne | aucun | Point de terminaison. Obligatoire pour `http` ; doit commencer par `http://` ou `https://`. |
| `headers` | table | `{}` | En-têtes de requête supplémentaires pour `http`. Les valeurs peuvent contenir `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | `false` garde l’entrée dans le fichier sans la démarrer. |
| `roles` | liste de chaînes | `[]` | Rôles auxquels le plugin s’applique. Vide signifie tous. Une entrée correspond exactement au tag de l’agent en cours, ou nomme son espace de noms, `developer` couvre donc aussi `developer:acme`. |
| `timeout_seconds` | entier | aucun | Secondes, de 1 à 3600. C’est le temps qu’obtient `initialize` et le maximum pour tout autre événement. Voir [Limites de temps](#limites-de-temps). |
| `install_manifest` | chaîne | aucun | URL `https://` d’une version signée. Voir [Téléchargement à la première utilisation](#téléchargement-à-la-première-utilisation). |
| `install_key` | chaîne | aucun | Base64 de la clé publique Ed25519 de 32 octets avec laquelle la version doit être signée. Obligatoire avec `install_manifest`, et valide seulement avec lui. |

`{{ENV:KEY}}` dans `command`, `args` et les valeurs d’en-têtes est remplacé par la variable d’environnement. Si l’une est absente ou vide,
le plugin ne démarre pas et l’utilisateur voit un avis.

### Types de connexion

Les trois transportent des messages JSON-RPC 2.0. La méthode d’une requête est le nom de l’événement, `params` est l’événement et `result` de
la réponse est la réponse du plugin.

| Type | Comment Octomind se connecte | Découpage |
|------|----------------------|---------|
| `stdio` | Démarre `command` avec `args` et parle par son entrée et sa sortie standard. L’erreur standard est écrite dans le journal de débogage. | Un objet JSON par ligne, dans les deux sens. |
| `socket` | Se connecte au socket Unix à `path`. Quand rien ne répond et que `command` est défini, démarre le programme détaché et réessaie pendant 5 secondes. Non pris en charge sous Windows. | Un objet JSON par ligne, dans les deux sens. |
| `http` | Envoie chaque message en POST à `url`. | Un objet JSON par corps de requête. Le corps de réponse est une réponse JSON-RPC. Un statut hors 2xx compte comme un échec. |

Détails qui comptent pour écrire le programme :

- Sur `stdio` et `socket`, une requête porte un `id` et le plugin répond avec le même `id`.
  Un message sans `id` est une notification : n’y répondez pas. Une ligne de sortie standard qui n’est ni une réponse JSON-RPC
  ni une notification `progress` est ignorée, une ligne de journal égarée ne fait donc aucun mal.
- Une réponse porte soit `result`, soit `error` (`code` et `message`). Une `error` compte comme un événement échoué.
- Octomind garde une connexion par plugin pour tout le processus. Toutes les sessions la partagent et les requêtes se distinguent par
  `id`, un plugin peut donc recevoir en même temps des requêtes de deux sessions.
- Un programme `stdio` tourne dans son propre groupe de processus, Ctrl+C dans le terminal ne l’atteint donc pas. Octomind le termine
  quand il se termine lui-même. Un programme `socket` démarré par Octomind est détaché et peut servir d’autres processus Octomind.
- Sur `http`, une notification est un POST dont le corps de réponse est ignoré ; elle a 10 secondes.

### L’entrée d’une nouvelle configuration

Une nouvelle configuration liste Besydr comme entrée `stdio` avec `command = "besydr"` et `args = ["connect"]`, plus `install_manifest` et `install_key` pour le téléchargement à la première utilisation. Il n’existe pas de type de connexion nommé `connect` : `besydr connect` est un programme qu’Octomind démarre comme tout autre plugin `stdio`. Voir [Comment ça marche](#comment-ça-marche).

### Téléchargement à la première utilisation

Quand `command` n’est pas installé, Octomind peut le télécharger. Cela exige `install_manifest` et `install_key`, ne marche que
pour `stdio` et `socket`, et a lieu à la première connexion du plugin. Pour `socket`, seulement quand rien ne
répond sur `path`. Le téléchargement exige que `command` soit un nom de programme simple : une `command` avec un séparateur de chemin est utilisée
telle quelle et jamais téléchargée. Octomind cherche le programme dans cet ordre : `command` elle-même quand elle contient un séparateur de
chemin, puis `PATH`, puis `plugins/<name>/` dans le répertoire de données d’Octomind, puis le téléchargement. Un programme
installé n’est jamais remplacé par une version plus récente. La ligne qui dit ce qui a été installé ne va que dans le journal de débogage.

Le manifeste est un fichier JSON avec une `version` et une table `targets`. Chaque cible est un build pour une machine, avec
l’`url` d’une archive et son `sha256` :

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind choisit la cible de la machine : `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-pc-windows-msvc` ou `aarch64-pc-windows-msvc`. Les étapes, dans l’ordre :

1. Récupérer le manifeste (64 KiB au plus) et sa signature détachée à la même URL plus `.sig`, en base64 standard.
2. Vérifier la signature sur les octets exacts du manifeste avec `install_key`. En cas de discordance, rien n’est installé.
3. Récupérer l’archive en `https` (200 MiB au plus) et vérifier son SHA-256 contre le manifeste avant de l’ouvrir.
4. En extraire la seule entrée d’archive nommée comme `command` (`.tar.gz` sous Linux et macOS, `.zip` sous Windows). Une entrée avec
   un chemin absolu ou `..` fait échouer toute l’archive.
5. Écrire le programme dans `plugins/<name>/` et sa version dans `plugins/<name>/version`.

Le répertoire de données est `OCTOMIND_DATA_DIR`, ou `~/.local/share/octomind` sous macOS et Linux et
`%LOCALAPPDATA%/octomind` sous Windows. Une connexion comprenant un téléchargement peut prendre jusqu’à 300 secondes. Chaque requête
réseau du téléchargement abandonne après 30 secondes sans données, et le programme décompressé peut faire 1 GiB au plus. Ensuite,
la négociation démarre avec sa propre limite de temps.

## Négociation

Au début de chaque session, pour chaque plugin activé dont les rôles correspondent, Octomind envoie une requête de méthode
`initialize` :

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` liste tous les événements qu’Octomind peut envoyer, chacun avec les effets qu’il applique pour cet événement (l’exemple est réduit à
trois entrées). Un plugin peut la lire pour savoir ce que l’hôte en face de lui gère. Le plugin répond :

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| Champ de la réponse | Type | Signification |
|---------------------|------|---------|
| `protocol` | entier | Obligatoire. Doit valoir `1`, la version que parle Octomind. Tout autre nombre désactive le plugin pour la session. |
| `plugin` | objet | Obligatoire. `name` et `version`, deux chaînes. |
| `subscribe` | liste de chaînes | Obligatoire. Les événements que veut le plugin. Octomind n’envoie jamais un événement non listé. Un nom qui n’est pas un événement est ignoré. |
| `options` | objet | Optionnel. La quantité de données voulue par le plugin. Voir la table plus bas. |
| `status_fields` | liste | Optionnel. Champs que le plugin ajoute à la ligne de statut de l’agent : `name`, `instruction` (ajoutée au prompt de la ligne de statut), `default` (montré dans le gabarit) et en option `example` (montré dans la ligne d’exemple, `default` s’il manque). La valeur analysée revient dans `status.fields` sous `name`. |
| `commands` | liste | Optionnel. Commandes slash fournies par le plugin : `name` (sans la barre), `hint` et `description`. Elles arrivent sous l’événement `command`. |
| `timeouts` | table | Optionnel. Secondes qu’Octomind attend une réponse sans nouvelles du plugin, par nom d’événement. Voir [Limites de temps](#limites-de-temps). |

Champs de la requête : `protocol` (entier), `host` (`name` et `version`) et `events` (nom d’événement vers liste de noms
d’effets).

Un plugin qui ne répond pas à `initialize` à temps, répond par une erreur, parle un autre numéro de protocole ou envoie une
réponse illisible est désactivé pour la session. L’utilisateur voit un avis, `plugin 'name' is off for this session:
reason`, et la session suivante réessaie.

Options, toutes facultatives. Sans option, l’hôte envoie le défaut simple.

| Option | S’applique à | Signification |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | N’envoyer le texte d’un résultat que s’il a au moins ce nombre de tokens. Les résultats plus petits arrivent quand même avec `result_hash`, `size_tokens` et `size_bytes`. Un résultat qu’un plugin a déjà remplacé dans ce tour est toujours envoyé. |
| `result_chars` | tout événement avec `messages` | Couper à ce nombre de caractères le contenu des messages de rôle `tool`. |
| `returned_chars` | `tool.after` | Envoyer `returned` pour un appel dont l’agent n’a pas vu le résultat tel que l’outil l’a renvoyé, avec son texte coupé à ce nombre de caractères. Sans l’option, `returned` n’est jamais envoyé. |
| `diff_chars` | `turn.end` | Envoyer le `diff` ou le `head` de chaque fichier modifié, coupé à ce nombre de caractères, et `tree_status`. Sans elle, l’hôte n’envoie que `path` et `exists` par fichier. |
| `read_max_files` | `read` | Le nombre maximal de fichiers que l’hôte envoie pour une réponse. 200 au plus. |
| `read_max_file_bytes` | `read` | Le plus grand fichier que lit l’hôte. Les plus grands arrivent avec `skipped: too_large`. 65536 au plus. |

## Champs présents dans chaque événement

`params` de chaque événement contient ces champs, puis la charge de l’événement.

| Champ | Type | Signification |
|-------|------|---------|
| `session_id` | chaîne | Stable pendant toute la session, y compris après une reprise. |
| `parent_session_id` | chaîne, optionnel | Défini pour la session d’un sous-agent. |
| `role` | chaîne | Le rôle qu’exécute la session. |
| `workdir` | chaîne | Répertoire de travail de la session. |
| `project` | chaîne | Nom de base de la racine du dépôt, ou du workdir hors d’un dépôt. |
| `git_remote` | chaîne, optionnel | URL du dépôt distant `origin`, quand le workdir en a un. Un identifiant stocké dans l’adresse est retiré : utilisateur et mot de passe pour `http(s)`, le mot de passe pour les autres schémas. |
| `model` | chaîne, optionnel | Le modèle vers lequel vont les requêtes de l’agent, en `provider:model`. Absent sur les événements envoyés depuis des endroits sans session de chat sous la main, comme `judge`, `subagent.start` et `subagent.end`. |
| `messages` | liste | Messages ajoutés à la session depuis le dernier événement auquel ce plugin a répondu. Avec `messages_reset`, c’est la liste complète. Vide sur `subagent.start`, `subagent.end` et `judge`, envoyés depuis des endroits sans liste de messages ; ces événements ne déplacent pas le curseur. |
| `messages_reset` | bool | L’hôte a réécrit son historique (compression, reprise, retour arrière). `messages` remplace alors tout ce que le plugin détient pour cette session. |
| `status` | objet, optionnel | La ligne de statut analysée dans le dernier message de l’assistant : `state` (`exploring`, `progressing`, `blocked`, `need_input` ou `done`), `focus`, `next`, `carry` (liste de chaînes) et `fields` (valeurs des champs enregistrés par le plugin, par nom). |
| `rule_matches` | liste | Règles enregistrées par ce plugin qui ont correspondu depuis l’événement précédent : `id` et `outcome` (`applied`, ou `observed` pour une règle en mode `observe`). |
| `plan` | objet, optionnel | Le plan de l’hôte, quand il y en a un d’ouvert : `title`, `tasks`, `current`, `touched_at` et `task_start_index`. Chaque tâche a `title`, `done_when`, `done` et en option `valid_if` (`file_exists:<path>` ou `file_absent:<path>`) et `valid` (`false` quand `valid_if` ne tient plus). |
| `plan_error` | chaîne, optionnel | L’hôte n’a pas pu appliquer le dernier effet `plan`. Voici la raison. |
| `tools` | liste, optionnel | Les outils de la session. Toujours présent sur `session.start` ; ensuite seulement quand la liste a changé depuis l’événement précédent auquel ce plugin a répondu. Chaque outil a `name`, `server`, `description`, `parameters` (schéma JSON) et en option `read_only`. |
| `active_skills` | liste de chaînes | Noms des compétences actives maintenant. Envoyé quand non vide. |
| `files` | liste | Textes des fichiers que le plugin a demandés avec `read`. Voir [Lecture de fichiers](#lecture-de-fichiers). |
| `judged` | table | Combien de jugements de ce plugin ont changé ce qu’a fait l’hôte depuis l’événement précédent, par `purpose`. Envoyé quand non vide. Voir [judge](#judge). |

Un message a un `role` (`system`, `user`, `assistant` ou `tool`), un `content`, un `timestamp` (secondes depuis l’époque Unix) et
`managed`. `managed` est vrai pour un message `user` écrit par l’hôte ou un plugin, pas par la personne. Un tel message n’est jamais
la demande de l’utilisateur. Un message peut aussi porter `id`, `name`, `tool_call_id` et, pour un message d’assistant, `tool_calls` et
`thinking`.

Le curseur de messages n’avance que quand le plugin répond. Un événement échoué ou hors délai laisse ses messages à l’événement
suivant.

## Champs que toute réponse peut porter

La réponse est le `result` de la réponse JSON-RPC. Tous les champs sont optionnels, `{}` est donc une réponse valide. Un `result` `null` compte aussi
comme vide. Le nom d’un champ est le nom de son effet. Les effets qu’autorise un événement sont dans les sections suivantes.

| Champ | Type | Effet |
|-------|------|--------|
| `context` | liste de blocs | Définir ou vider des blocs de contexte nommés. |
| `pin` | liste de blocs | Définir ou vider des blocs épinglés nommés. |
| `usage` | liste | Ce que le plugin a dépensé en modèles depuis sa dernière réponse. |
| `report` | objet | Le détail que le plugin donne de ce qu’il a fait et dépensé. |
| `notice` | liste de chaînes | Lignes montrées à l’utilisateur. |
| `register` | objet | Règles et répertoires de compétences. |
| `history` | bool | Demander la liste complète des messages. |
| `read` | liste de chaînes | Fichiers que le plugin veut lire. |
| `plan` | objet | Modifier le plan de l’hôte. |
| `note` | liste de chaînes | Texte pour le modèle. |
| `replace_prompt` | chaîne | `prompt.submit` seulement. |
| `block` | chaîne | `prompt.submit` seulement. |
| `deny` | liste | `tool.before` seulement. |
| `lift` | liste | `tool.before` seulement. |
| `replace` | liste | `tool.after` seulement. |
| `result_note` | liste de chaînes | `tool.after` seulement. |
| `stop` | chaîne | `tool.after` seulement. |
| `continue` | chaîne | `turn.end` seulement. |
| `verified` | bool | `turn.end` seulement. |
| `inherit` | tout JSON | `subagent.start` seulement. |
| `output` | objet | `command` seulement. |
| `rows` | liste | `status` seulement. |
| `judgements` | table | `judge` seulement. |

## Événements

Les événements sont listés dans l’ordre où la boucle les atteint. Tout événement qui n’est pas une notification autorise les effets
`context`, `pin`, `usage`, `report`, `read`, `notice`, `register`, `history`, `plan` et `note`. Ce sont les effets
communs. Il y a deux sortes d’exceptions. `command` et `status` les autorisent tous sauf `note` et `plan`. `judge`
et `session.end` se déroulent hors de la conversation et n’autorisent que `usage`, `report` et `notice`. Une notification n’autorise aucun
effet. Chaque entrée ci-dessous ne liste que ce qu’elle ajoute.

Les événements sont envoyés aux plugins dans l’ordre de la configuration. Un seul plugin est interrogé à la fois. Certains événements s’arrêtent au premier
plugin qui répond d’une certaine façon ; c’est précisé événement par événement.

### session.start

Une session démarre ou reprend, ou `/done` a compressé son historique et redémarré la session. Il est envoyé une fois le prompt système définitif. Un sous-agent dans le processus reçoit son propre `session.start`.

| Champ | Type | Signification |
|-------|------|---------|
| `source` | chaîne | `startup`, `resume`, ou `compact` après `/done`. Le protocole nomme aussi `clear` et `fork` ; Octomind ne les envoie pas. |
| `system_prompt` | chaîne | Le prompt système de la session. |
| `interactive` | bool | Une personne est au terminal. Faux pour les exécutions uniques et les serveurs. |
| `can_read_saved_output` | bool | L’agent peut lire un fichier dans lequel l’hôte a enregistré la sortie complète d’un outil. |
| `inherited` | tout JSON, optionnel | La valeur transmise par une session parente avec `inherit`. |
| `capabilities` | liste de chaînes | Capacités disponibles au rôle de la session. Envoyé quand non vide. |
| `context_files` | liste de chaînes | Chemins absolus des fichiers d’instructions déjà dans le contexte du modèle, comme `AGENTS.md`. Envoyé quand non vide. |

Effets supplémentaires : aucun.

### prompt.submit

L’utilisateur a envoyé un prompt, avant que le modèle le voie.

| Champ | Type | Signification |
|-------|------|---------|
| `prompt` | chaîne | Le prompt. Chaque plugin le voit tel que le précédent l’a laissé. |
| `original` | chaîne, optionnel | Le texte tel que tapé, quand une règle intégrée l’a réécrit. |
| `carried_summary` | chaîne, optionnel | Le résumé par l’hôte du travail antérieur, quand une compression en a laissé un. |
| `goal` | chaîne, optionnel | L’objectif qu’enregistre ce résumé. |

Effets supplémentaires : `replace_prompt`, `block`. Le premier plugin qui bloque l’emporte et les suivants ne sont pas interrogés.

### request.before

Avant chaque requête au modèle.

| Champ | Type | Signification |
|-------|------|---------|
| `phase` | chaîne | `turn_start` (première requête d’un tour), `follow_up` (après une série d’appels d’outils) ou `continuation` (après un effet `continue`). |
| `turn` | chaîne | `user` quand le tour appartient à la dernière tâche de l’utilisateur, `system` quand l’hôte l’a lancé (résultat en arrière-plan, planification, hook). |
| `free_context_tokens` | entier, optionnel | Tokens restants estimés dans la fenêtre de contexte. Octomind ne l’envoie pas encore. |
| `pending_async` | bool | Du travail en arrière-plan de cette session tourne encore. |

Effets supplémentaires : aucun. Un bloc `context` de la réponse s’applique à la requête au modèle annoncée par cet événement.

### tool.before

Avant qu’une série d’appels d’outils s’exécute.

| Champ | Type | Signification |
|-------|------|---------|
| `calls` | liste | Les appels de la série. Chacun a `id`, `tool`, `server`, `capability` (optionnel), `arguments`, `denied` (optionnel), `rules` et `script_call_id` (optionnel). |

`denied` est défini quand une règle intégrée a déjà refusé l’appel ; le plugin n’est pas interrogé à ce sujet. `rules` liste les id des
règles enregistrées par ce plugin qui refuseraient l’appel.

Un appel fait par un script `code` est jugé à part, au moment où il va s’exécuter, avec `script_call_id` égal à l’id de
l’appel `code`. Ses `messages` sont la conversation telle que la série l’a trouvée. Les notes et un changement de plan de la réponse sont
appliqués à la fin de la série.

Effets supplémentaires : `deny`, `lift`. Le premier plugin qui envoie un `deny` l’emporte et les suivants ne sont pas interrogés. Un `deny` ou
`lift` qui nomme un `call_id` hors de cette série est ignoré. Un `lift` ne compte que pour les règles enregistrées par le même plugin.

### tool.after

Après une série d’appels d’outils, avant que le modèle voie les résultats. Sans `calls` et avec `background` défini, il signale
la sortie de jobs détachés arrivée entre deux séries.

| Champ | Type | Signification |
|-------|------|---------|
| `intent` | chaîne, optionnel | Ce que l’assistant a dit, ou pensé, quand il a fait les appels. |
| `calls` | liste | Une entrée par appel : `id`, `tool`, `server`, `arguments`, `error`, `denied`, `result`, `result_hash`, `size_tokens`, `size_bytes`, `mutation`, `command`, `free_form`, `paths`, `replaceable`, `returned` et `script_calls`. Voir plus bas. |
| `tree` | objet, optionnel | `before` et `after`, empreintes de l’arbre de travail autour de la série. Les deux sont vides quand l’hôte ne peut pas mesurer l’arbre. |
| `subagents` | objet, optionnel | Exécutions de sous-agents terminées dans cette série : `finished` et `verified`. |
| `background` | liste | Sortie de jobs détachés arrivée depuis l’événement précédent : `call_id`, `label` et `output`. |
| `stopping` | chaîne, optionnel | L’hôte termine le tour après cette série, pour cette raison. |
| `context_files` | liste de chaînes | Chemins absolus des fichiers d’instructions que l’hôte a mis dans le contexte du modèle pendant cette série. Envoyé quand non vide. |

Champs d’un appel :

| Champ | Signification |
|-------|---------|
| `error` | L’appel a échoué. |
| `denied` | Une règle a refusé l’appel, `result` est donc la raison, pas une sortie d’outil. |
| `result` | Texte du résultat après le plafond de taille propre à l’hôte. Absent quand le résultat est sous `min_output_tokens`. Un résultat qui n’est pas du texte brut arrive sous sa forme texte avec `replaceable` faux. |
| `result_hash` | Empreinte du texte complet du résultat, égale pour un texte égal. |
| `size_tokens`, `size_bytes` | Tokens estimés et longueur en octets du texte du résultat. |
| `mutation` | L’appel change un état, selon la classification des outils de l’hôte. |
| `command` | La commande que l’appel a exécutée, quand il en a exécuté une. |
| `free_form` | L’outil exécute une chaîne de commande libre, comme un shell. |
| `paths` | Chemins nommés dans les arguments, rendus absolus. |
| `replaceable` | L’hôte peut remplacer ce résultat et garder l’original lisible. |
| `returned` | `{error, text}` : ce que l’outil a renvoyé, quand l’agent voit autre chose. L’hôte remplace un résultat qui en répète un antérieur par une courte note marquée comme erreur, et coupe un gros résultat ; `returned` contient alors le drapeau d’erreur propre à l’outil et le début de son propre texte. Envoyé seulement à un plugin qui a défini `returned_chars`, et seulement quand `error` ou le début du texte diffère de ce que montre `result`. |
| `script_calls` | Pour un appel `code` : tous les appels d’outils faits par son script, dans l’ordre des appels, chacun avec les mêmes champs. Le `result` de l’appel `code` est ce que le script a affiché, le seul texte que l’agent a vu. Les appels de script ne sont jamais `replaceable` : c’est le script, pas l’agent, qui a lu leurs résultats. |

Effets supplémentaires : `replace`, `stop`, `result_note`. Chaque plugin voit les résultats que les plugins avant lui ont remplacés. Pour
un même appel, le texte d’un plugin ultérieur remplace celui d’un antérieur. Le premier plugin qui envoie un `stop` l’emporte et les suivants
ne sont pas interrogés.

### turn.end

L’agent s’est arrêté sans autre appel d’outil.

| Champ | Type | Signification |
|-------|------|---------|
| `turn` | chaîne | `user` ou `system`, comme dans `request.before`. |
| `answers` | liste de chaînes | Les textes finaux de ce tour, du plus ancien au plus récent. Il y en a plusieurs après un effet `continue`. |
| `pending_async` | bool | Du travail en arrière-plan reprendra ce tour plus tard, il n’est donc pas terminé. |
| `changes` | liste | Fichiers modifiés par les appels d’outils du tour, avec ce qui est sur disque maintenant : `path`, `exists` et, avec `diff_chars` défini, `diff` (contre le dernier commit ; absent hors d’un arbre de travail Git et pour un fichier inchangé), `head` (premières lignes, quand il n’y a pas de diff) et `truncated` (l’hôte a coupé le texte à sa limite). |
| `tree_status` | liste de chaînes | Lignes de `git status --porcelain`, plafonnées par l’hôte. Envoyé seulement avec `diff_chars`. |
| `tree` | chaîne, optionnel | Empreinte de l’arbre de travail maintenant. |
| `requests` | entier | Requêtes au modèle faites depuis le début du tour. |
| `stopped` | chaîne, optionnel | Pourquoi l’hôte a lui-même terminé le tour, par exemple `loop`. |
| `background` | liste | Sortie de jobs détachés, comme dans `tool.after`. |

Effets supplémentaires : `continue`, `verified`. Le premier plugin qui envoie un `continue` l’emporte et les suivants ne sont pas interrogés.
`verified` n’est transmis que quand chaque plugin qui en a envoyé un a dit `true`.

Un `continue` ajoute son texte comme message écrit par l’hôte, pas par l’utilisateur, et lance une autre requête au modèle avec la
phase `continuation`. Quand l’agent s’arrête à nouveau, `turn.end` est renvoyé. Octomind suit au plus 5 prolongations dans
un tour utilisateur et ignore les suivantes. Une `note` envoyée avec `turn.end` est écrite aussitôt dans l’historique.

### compact.before

Avant que la compression retire d’anciens messages de l’historique.

| Champ | Type | Signification |
|-------|------|---------|
| `forced` | bool | L’utilisateur l’a demandée, par exemple avec `/done`. |

Effets supplémentaires : aucun.

### compact.after

Une notification après une compression. L’événement suivant porte le nouvel historique avec `messages_reset`.

| Champ | Type | Signification |
|-------|------|---------|
| `carried_summary` | chaîne, optionnel | Le résumé par l’hôte du travail compressé. |
| `goal` | chaîne, optionnel | L’objectif qu’enregistre ce résumé. |

Pas de réponse, pas d’effets.

### subagent.start

Un sous-agent va démarrer.

| Champ | Type | Signification |
|-------|------|---------|
| `child_session_id` | chaîne, optionnel | Absent quand l’id de l’enfant n’est pas connu avant son démarrage. |
| `prompt` | chaîne | La tâche donnée au sous-agent. |
| `system_prompt` | chaîne, optionnel | Le prompt système du sous-agent. |

Effets supplémentaires : `inherit`. La valeur va au `session.start` du même plugin dans le sous-agent, sous `inherited`. Une `note`
envoyée avec cet événement est abandonnée, le sous-agent n’ayant pas encore de session.

### subagent.end

Une notification de fin d’un sous-agent. Charge : `child_session_id` (chaîne, optionnel). Pas de réponse, pas d’effets.

### command

L’utilisateur a lancé une commande slash que le plugin a déclarée dans `commands`. Seul le plugin propriétaire est interrogé.

| Champ | Type | Signification |
|-------|------|---------|
| `name` | chaîne | La commande, sans la barre. |
| `arguments` | chaîne | Tout ce que l’utilisateur a tapé après le nom. |

Effets supplémentaires : `output`.

#### La vue de la réponse d’une commande

`output` peut porter une `view` : la réponse décrite par son sens, pour qu’Octomind la dessine dans son propre style, comme un bloc titré de lignes avec une ligne de clôture. Le plugin dit ce qu’est chaque morceau de texte, et l’hôte choisit la mise en page et les couleurs. `text` reste la même réponse en mots simples, pour un hôte ou client qui ne dessine pas de vue. La vue de n’importe quel plugin est dessinée ; sans elle, le terminal montre `text` dans un cadre au nom du plugin.

| Champ de `view` | Type | Signification |
|-------|------|---------|
| `title` | chaîne | Montré dans les lignes d’ouverture et de clôture. La commande telle que tapée s’il manque. |
| `subtitle` | chaîne | Montré après le titre dans la ligne d’ouverture. |
| `rows` | liste de lignes | Le corps du bloc, dans l’ordre. |
| `status` | `ok` ou `error` | Comment est dessinée la ligne de clôture. `ok` s’il manque. |
| `summary` | chaîne | Montré après le titre dans la ligne de clôture. Avec `error`, il dit ce qui a échoué. |

| Champ d’une ligne | Type | Signification |
|-------|------|---------|
| `kind` | chaîne | La place de la ligne dans le bloc. Voir plus bas. |
| `key` | chaîne | `pair` seulement : le libellé après lequel la valeur est alignée. |
| `spans` | liste de segments | Le texte de la ligne, en morceaux portant chacun leur ton. |

| Champ d’un segment | Type | Signification |
|-------|------|---------|
| `text` | chaîne | Le morceau de texte. |
| `tone` | chaîne | Ce que signifie le texte. `plain` s’il manque. |

Sortes de lignes :

| `kind` | Signification |
|------|---------|
| `section` | Un titre au bord du bloc, auquel appartiennent les lignes suivantes. |
| `pair` | Un libellé et sa valeur, en retrait sous une section. Les libellés d’une vue partagent une colonne. |
| `line` | Une ligne au bord du bloc : une note, une indication, un message d’état vide. |
| `blank` | Une ligne vide. |
| `text` | Une ligne en retrait sous une section. |

Tons :

| `tone` | Signification |
|------|---------|
| `plain` | Aucun sens particulier. |
| `muted` | Détail secondaire : métadonnées, indications. |
| `strong` | Le contenu principal d’une ligne. |
| `accent` | Un nom ou un état à distinguer de ses voisins. |
| `good` | Réussite, ou état terminé. |
| `warn` | À regarder : résultat vide, avertissement, état ouvert. |
| `highlight` | L’élément le plus important de sa sorte. |

Un `kind` que l’hôte ne connaît pas est dessiné comme `text`, et un `tone` inconnu comme `plain`. Un plugin récent peut ainsi envoyer des sortes et des tons qu’un Octomind plus ancien ne dessine pas.

### status

`/info` ou un client connecté demande l’état du plugin. La charge est vide.

Effets supplémentaires : `rows`. Les lignes de tous les plugins qui en ont envoyé sont affichées.

### judge

Octomind tranche quelques choses par une règle fixe et demande à ses plugins un jugement qui peut changer le résultat. Un
plugin sans jugement répond par aucun, et le résultat de la règle tient. Le premier plugin qui renvoie des jugements
l’emporte et les suivants ne sont pas interrogés.

| Champ | Type | Signification |
|-------|------|---------|
| `purpose` | chaîne | Ce que l’hôte décide avec la réponse. Voir la table ci-dessous. |
| `subject` | tout JSON | Sur quoi portent les questions. |
| `questions` | table | Questions sur le sujet, par id. Une question est `{type: "yes_no", text}` ou `{type: "choice", text, options}`, où `options` associe à chaque nom d’option ce qu’il représente. |
| `items` | objet, optionnel | Parties du sujet qui reçoivent chacune la même question oui-ou-non : `key`, `question` et `items`, une liste de `{id, data}`. Le plugin décide combien de parties un appel au modèle lit. Il montre au modèle `subject` avec les `data` de ces parties en liste sous `key`, et pose `question` une fois par partie avec `{slot}` remplacé par la place de la partie dans cette liste et `{id}` par son id. |

| `purpose` | Envoyé quand | Ce que change la réponse |
|-----------|-----------|-------------------------|
| `skills` | Un message utilisateur n’a correspondu à aucune compétence par règle. Un choix parmi les compétences non actives et `none`. | La compétence choisie est activée quand sa probabilité est d’au moins 0.6. |
| `capabilities` | Un message utilisateur, après le classement des capacités par similarité de texte. Un choix parmi les 5 meilleures et `none`. | Une capacité choisie par similarité est abandonnée quand le choix lui donne moins de 0.05. Quand aucune n’avait été retenue par similarité, celle que désigne le choix est activée à partir de 0.6. |
| `compression` | Octomind s’apprête à compresser l’historique. Posée une fois par compression. `items` contient les résultats d’outils qu’elle résumerait. | Un résultat dont la probabilité d’être encore nécessaire est sous 0.5 est écarté de ce qui est résumé et reste lisible dans l’archive. |

Le routage automatique des taps utilise son propre calculateur de score et n’émet pas d’événement `judge`.

Effets supplémentaires : `judgements`, une table de l’id de question, et de l’id d’élément pour `items`, vers la réponse :
`{type: "yes_no", yes}` avec la probabilité du oui, ou `{type: "choice", choice, probabilities}` avec l’option la plus
probable et la probabilité de chaque option. Une question à laquelle le plugin n’a pas pu répondre est omise. Un choix absent
des options est ignoré. Quand un jugement change ce que fait Octomind, le plugin l’apprend dans `judged` avec son
événement suivant.

### session.end

La session se termine. Octomind attend au plus 5 secondes la réponse, quoi que le plugin ait déclaré, pour que la sortie ne soit
jamais retenue ; un travail plus long doit aller en arrière-plan.

| Champ | Type | Signification |
|-------|------|---------|
| `reason` | chaîne | `exit` (la session se termine, ou un sous-agent dans le processus finit) ou `switch` (l’utilisateur est passé à une autre session). Le protocole nomme aussi `clear` et `error` ; Octomind ne les envoie pas. |

Effets autorisés : `usage`, `report` et `notice` seulement. Ils sont montrés et stockés avec la session avant sa fermeture.

### Autres messages

Trois méthodes ne sont pas des événements. `session.history` est une notification avec la liste complète des messages, envoyée une fois après qu’une réponse
l’a demandée avec `history`. Elle porte les champs communs, `messages_reset` vrai et aucune charge. `cancel` est une
notification avec `params` `{"id": <n>}`. Elle dit au plugin qu’Octomind n’attend plus la réponse à la requête
`n`, parce qu’elle a dépassé le délai ou que l’utilisateur a fait Ctrl+C. Le plugin arrête ce travail et ne garde aucun état que la réponse aurait
validé. Sur `http`, il n’y a pas de connexion à prévenir, `cancel` part donc comme un POST au mieux.

`progress` va dans l’autre sens : c’est une notification qu’envoie le plugin, avec `params` `{"id": <n>}`, pendant qu’il travaille encore
à la requête `n`. Voir [Limites de temps](#limites-de-temps). Sur `http`, il n’y a pas de canal pour elle.

## Effets

Un effet que l’événement n’autorise pas est ignoré. Octomind écrit une ligne dans le journal de débogage et rien d’autre ; l’utilisateur ne voit aucun
avis, et le reste de la réponse compte toujours.

Aucun effet ne modifie ni ne retire un message qu’une requête au modèle a déjà porté : les effets ne font qu’ajouter des messages. Chaque requête
prolonge alors la précédente, les fournisseurs qui mettent en cache par préfixe de prompt réutilisent donc leur cache à chaque appel.

| Effet | Valeur | Ce que fait Octomind |
|--------|-------|--------------------|
| `context` | liste de `{name, text}` | Garde le bloc par `name` et écrit son texte dans l’historique, juste avant la requête suivante au modèle, comme message géré par le système nommé `plugin_context:<plugin>:<name>`. Le texte n’est réécrit que quand il change, ou quand une compression a retiré la copie antérieure. Un bloc du même `name` est remplacé. Sans `text`, le bloc est retiré et rien n’est ajouté à l’historique ; les copies déjà écrites y restent. |
| `pin` | liste de `{name, text, items, standing}` | Conserve le texte à travers chaque compression et le récite près de la fin du contexte. Un bloc avec `standing: true` n’est pas récité : octomind l’envoie comme message à part quand il change et après qu’une compression l’a retiré, et ne le répète jamais en fonction du volume de texte accumulé. `items` sont des lignes que l’hôte garde comme éléments distincts quand il compresse l’historique. Un élément est une chaîne, ou `{text, label, from_request}` : le résumé compressé le liste comme `label: text` (`constraint: text` sans libellé), et avec `from_request` il nomme le message de l’utilisateur comme source quand ce message contient le texte. Sans `text`, le bloc est retiré. Les blocs épinglés d’un plugin sont joints dans l’ordre de leur première définition. Les blocs épinglés sont stockés avec la session. |
| `usage` | liste de `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` | Impute la dépense au coût de la session sous le plugin. `label` s’affiche dans `/info`, `cost` est en dollars américains et jamais négatif, `wall_ms` en millisecondes, `blocking` dit que l’agent a attendu les appels. |
| `report` | `{mechanics, totals}` | Stocke la comptabilité du plugin pour la session comme données, pour la sortie de coût lisible par machine. Un nouveau rapport remplace le précédent. `mechanics` associe un nom à un JSON quelconque ; `totals` contient `chat_calls`, `decision_calls`, `wall_blocking_ms`, `wall_background_ms` (à omettre quand le plugin ne sait pas), `api_ms`, `input_tokens`, `output_tokens`, `reasoning_tokens` et `cost`. |
| `notice` | liste de chaînes | Montre chaque entrée à l’utilisateur en avis estompé. Une entrée peut avoir plusieurs lignes. |
| `register` | `{rules, skill_dirs}` | `rules` est un texte TOML au format de `.agents/guardrails.toml` ; chaque règle a un `id` et un `mode`, `apply` ou `observe` (une correspondance est enregistrée et rien n’est fait). `skill_dirs` est une liste de `{id, path, mode}`. Renvoyer `register` remplace ce que le plugin avait enregistré. |
| `history` | `true` | Envoie une fois la liste complète des messages en notification `session.history`. Destiné à un plugin qui a perdu son état. |
| `read` | liste de chemins ou motifs | Lit les fichiers pour l’événement suivant. Voir [Lecture de fichiers](#lecture-de-fichiers). |
| `plan` | `{action, ...}` | Modifie le plan de l’hôte. `start` prend `title` et `tasks` ; `advance` prend `summary` ; `revise` prend `reason` et `tasks` ; `finish` prend `summary`. Une tâche est `{title, done_when}`. Si plusieurs plugins envoient un changement de plan pour un même événement, le premier l’emporte et les autres sont ignorés. Si l’hôte ne peut pas appliquer le changement, le plugin apprend la raison dans `plan_error` avec son événement suivant. |
| `note` | liste de chaînes | Met chaque entrée en file pour le modèle comme retour géré par le système, et l’écrit dans l’historique juste avant la requête suivante au modèle. Dans une note envoyée avec `plan`, `{plan_checklist}` devient la liste de contrôle de l’hôte après le changement. |
| `result_note` | liste de chaînes | Comme `note`, mais écrite juste après les résultats de la série, avant que l’hôte compresse l’historique ou ajoute ses propres rappels. Destiné à un retour qui porte sur ces résultats. |
| `replace_prompt` | chaîne | Remplace le texte du prompt de l’utilisateur. |
| `block` | chaîne | Arrête le prompt et montre ce message à l’utilisateur. La session continue. |
| `deny` | liste de `{call_id, reason}` | N’exécute pas l’appel. Le modèle reçoit `reason` comme résultat de l’appel. |
| `lift` | liste de `{call_id, rules}` | Laisse l’appel passer les règles nommées, si ce plugin les a enregistrées. Les id de règles d’un autre plugin sont abandonnés. |
| `replace` | liste de `{call_id, text, keep_original}` | Remplace le texte d’un résultat. `call_id` est un appel de cette série ou le `call_id` d’une sortie en arrière-plan. Dans `text`, `{original_path}` devient le chemin du fichier où l’hôte a enregistré l’original. Avec `keep_original`, l’hôte enregistre l’original là où l’agent peut le lire ; quand il ne peut pas, il laisse le résultat tel quel. |
| `stop` | chaîne | Termine le tour avec cet avis et n’envoie plus de requête. |
| `continue` | chaîne | Poursuit le tour avec ce texte comme saisie suivante. |
| `verified` | bool | Le plugin a vérifié le travail du tour et l’a trouvé complet. L’hôte le transmet à une session parente comme verdict du sous-agent. |
| `inherit` | tout JSON | Une valeur remise au `session.start` du sous-agent. |
| `output` | `{text, data, view}` | Le résultat d’une commande. `text` est montré à l’utilisateur ; `data` est un résultat structuré pour les clients qui l’affichent eux-mêmes ; `view` décrit la réponse pour qu’Octomind la dessine dans son style. Voir [La vue de la réponse d’une commande](#la-vue-de-la-réponse-dune-commande). |
| `rows` | liste de `{label, value}` | Paires libellé et valeur pour `/info`. |
| `judgements` | table d’id vers `{type, ...}` | Les réponses à un événement `judge`. Voir [judge](#judge). |

## Lecture de fichiers

Un plugin qui veut voir des fichiers du projet envoie `read` avec des chemins ou des motifs relatifs au répertoire de travail. L’hôte
les lit après la réponse et envoie les textes avec l’événement suivant, dans `files`. Chaque entrée de `files` :

| Champ | Signification |
|-------|---------|
| `path` | Chemin relatif au répertoire de travail. |
| `hash` | SHA-256 des octets du fichier, en hexadécimal. Vide quand le fichier n’a pas été lu. |
| `text` | Le texte du fichier. Absent quand le fichier n’a pas été lu. |
| `skipped` | Pourquoi le fichier n’a pas été lu. Absent quand `text` est défini. |

L’hôte ne lit que des fichiers texte ordinaires à l’intérieur du répertoire racine Git du workdir que Git n’ignore pas.
Hors d’un dépôt Git, le workdir lui-même est la limite et rien n’est vérifié contre les règles d’exclusion. Les liens symboliques
qui sortent de la limite sont refusés.

| `skipped` | Signification |
|-----------|---------|
| `missing` | Le chemin n’existe pas ou n’est pas un fichier ordinaire. |
| `outside` | Le chemin est absolu, commence par `~` ou quitte le répertoire autorisé par `..` ou un lien. |
| `ignored` | Git ignore le fichier. |
| `not_text` | Le fichier n’est pas de l’UTF-8 valide. |
| `too_large` | Le fichier dépasse `read_max_file_bytes`. |

Limites : au plus `read_max_files` fichiers par réponse et au plus `read_max_file_bytes` octets par fichier, avec les
plafonds propres à l’hôte de 200 fichiers et 65536 octets. Un plugin peut les abaisser, pas les relever. Les entrées refusées comptent
dans la limite de fichiers. Un motif contient `*`, `?` ou `[` ; toute autre entrée est un chemin. Dans un dépôt, Git liste les
fichiers qu’un motif atteint, y compris ceux qu’il ne suit pas encore, mais jamais les ignorés.

Quand un fichier est renvoyé :

- Avant `prompt.submit` et `tool.after`, l’hôte compare avec le disque chaque fichier envoyé. Un fichier dont le contenu
  a changé est mis en file avec son nouveau texte. Un fichier disparu est mis en file une fois comme `missing`.
- Avant `prompt.submit` seulement, les fichiers correspondant à un motif donné plus tôt par le plugin et pas encore envoyés sont aussi lus, un
  nouveau fichier correspondant à un motif arrive donc avec le prompt suivant.
- Un fichier trop grand ou non textuel n’est pas renvoyé tant qu’il n’a pas changé.

## Ordre, limites de temps et échecs

### Ordre entre les plugins

Les plugins sont interrogés l’un après l’autre, dans l’ordre de la liste `plugins`. La section des événements dit où la première
réponse l’emporte et où chaque plugin voit le résultat du précédent. Pour les autres effets, les réponses s’additionnent.

### Limites de temps

Octomind attend la réponse à une requête un temps limité sans nouvelles du plugin.

- `initialize` : le `timeout_seconds` de l’entrée, ou 30 secondes sans lui. C’est toute l’attente : une notification `progress`
  ne la prolonge pas.
- Tout autre événement : le plugin déclare les secondes dans `timeouts` par nom d’événement, et 30 secondes est la limite d’un événement
  qu’il n’a pas listé. Le `timeout_seconds` de l’entrée ne peut qu’abaisser cette limite : avec `timeout_seconds = 300` et aucune
  déclaration pour un événement, la limite reste 30 secondes. La limite n’est jamais sous 1 seconde ni au-dessus de 3600.
- Sur `stdio` et `socket`, une notification `progress` pour la requête relance cette attente. Un plugin qui a besoin
  de plus que sa limite pour une réponse en envoie une de temps en temps pendant son travail et n’est pas pris pour mort. Quoi
  qu’il arrive, Octomind cesse d’attendre 3600 secondes après l’envoi de la requête. Sur `http`, la limite est toute l’attente.
- `session.end` a au plus 5 secondes.
- Les notifications ont la même limite pour être écrites sur la connexion. Sur `http`, 10 secondes.

### Échecs

Un événement échoue quand le plugin ne répond pas à temps, que la connexion est fermée, que le plugin envoie une `error` ou que la
réponse est illisible. L’agent continue sans la réponse du plugin ; aucun effet de cet événement n’est appliqué. Octomind
met en file un avis : `plugin 'name' did not answer EVENT: reason`. Tout événement répondu remet le compte d’échecs à zéro.

Après 3 échecs d’affilée, le plugin est mis en pause, avec l’avis
`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`. Un plugin en pause ne
reçoit rien. La pause finie, l’événement suivant auquel il est abonné est envoyé à l’essai. S’il répond, il est
de retour, avec l’avis `plugin 'name' answers again`. Sinon, il est remis en pause deux fois plus longtemps, jusqu’à 600
secondes. Une pause ne dure jamais jusqu’à la fin de la session.

Si une connexion `stdio` ou `socket` est fermée, Octomind se reconnecte avant l’événement suivant et répète `initialize`.
Le plugin a pu perdre ce qu’il savait, cet événement porte donc la liste complète des messages avec `messages_reset`.

Un avis, mis en file par Octomind ou envoyé par un plugin comme `notice`, s’affiche sur l’erreur standard, et seulement quand
l’erreur standard est un terminal et que le format de sortie n’est pas `jsonl`. Avec `--format jsonl`, avec l’erreur standard envoyée vers un
fichier ou un pipe, et pour les clients ACP et WebSocket, les avis sont abandonnés.

L’avis qu’un plugin est en pause et celui qu’il a échoué à la négociation font exception. Là où un avis n’est pas
montré, Octomind signale le même texte comme erreur : `octomind run` l’affiche sur l’erreur standard dans tous les formats de sortie,
et les serveurs ACP et WebSocket l’écrivent dans leur fichier journal (`acp-debug.log`, `websocket-debug.log` dans le répertoire
des journaux).

Pendant qu’un plugin est en pause, ses blocs de contexte, blocs épinglés et commandes restent comme ils étaient. Un plugin qui a échoué à sa
première négociation est désactivé pour cette session, avec un avis ; on ne lui envoie ni ne demande rien, et la session suivante
réessaie.

### À travers une reprise

Un plugin garde son propre état, indexé par `session_id`. Pour chaque plugin, Octomind stocke deux choses avec la session : ses
blocs épinglés et ses champs de statut. À la reprise de la session, `session.start` a `source` `resume`, les éléments stockés
sont remis aux plugins connectés et ceux d’un plugin non connecté sont abandonnés. Chaque plugin reçoit alors
la liste complète des messages, avec `messages_reset` vrai, avec son événement suivant. Tout le reste qu’un plugin a défini lors d’une exécution antérieure,
comme les blocs de contexte, n’est pas stocké et doit être renvoyé.

## Tutoriel : un plugin en cinq étapes

Ce tutoriel construit un programme Python, `plugin.py`, et ajoute un comportement par étape. Après l’étape 5, le plugin refuse
les commandes shell dangereuses, donne au modèle une instruction permanente, raccourcit les longs résultats d’outils et renvoie l’agent
au travail une fois après un tour qui a modifié des fichiers. Il n’utilise que la bibliothèque standard de Python. Le programme fini est
listé à la fin.

Après chaque étape, redémarrez Octomind. Un plugin `stdio` est démarré une fois par processus Octomind et garde son code jusqu’à la fin de ce
processus. Démarrez une session dans un terminal avec `octomind run` ; les avis ne s’affichent que sur un terminal interactif (voir
[Échecs](#échecs)).

### Où regarder quand rien ne se passe

Chaque étape se termine par ses vérifications. Celles-ci valent pour toutes :

- L’erreur standard du plugin va dans le journal de débogage, ligne par ligne, sous `Plugin 'tutorial' stderr: ...`. Activez le journal
  de débogage avec `log_level = "debug"` dans `config.toml` (nécessaire pour voir la négociation) ou avec `/loglevel debug` dans une
  session en cours. Voir [Mode débogage](../troubleshooting/01-common-issues.fr.md#mode-débogage).
- Un événement échoué est écrit dans le journal de débogage comme `Plugin 'tutorial' did not answer EVENT: reason`, et affiché en avis
  sur un terminal interactif.
- Ce programme déclare 5 secondes par événement. Une réponse plus lente est un échec, et Octomind envoie `cancel` pour cette requête.
- Octomind n’envoie que les événements de `subscribe`. Un nom de `subscribe` qui n’est pas un événement est abandonné, et seul le
  journal de débogage le dit.
- Une ligne de sortie standard qui n’est pas une réponse JSON-RPC est ignorée. Écrivez vos lignes de journal sur l’erreur standard.

### Étape 1 : négociation et avis au début de la session

Vous obtenez un programme qu’Octomind démarre, qui lui dit quels événements il veut et qui affiche une ligne au
début d’une session.

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

Le programme lit une requête par ligne. Une requête avec un `id` reçoit une réponse avec le même `id` ; une requête sans
est une notification et n’en reçoit pas. La réponse de négociation construit `subscribe` et `timeouts` à partir des gestionnaires enregistrés,
les étapes suivantes n’ont donc qu’à ajouter un gestionnaire. Un gestionnaire qui lève une exception reçoit en réponse une `error`, Octomind signale
alors la raison aussitôt sans attendre la limite de temps.

Ajoutez l’entrée à la liste `plugins` de `config.toml`, avec le vrai chemin du fichier :

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

Vous devez voir : au début de la session, une ligne estompée `tutorial plugin is connected`. Avec le journal de débogage activé, aussi
`Plugin 'tutorial' stderr: subscribing to session.start` et `Plugin 'tutorial' stderr: session.start <session id>`.

Si rien n’apparaît :

- Ni avis ni ligne d’échec : l’entrée a `enabled = false`, ou `roles` ne liste pas le rôle de la session, ou
  la sortie n’est pas un terminal interactif. Consultez le journal de débogage.
- `plugin 'tutorial' is off for this session: ...` : la négociation a échoué, et la raison suit les deux-points. Une raison
  commençant par `Failed to start plugin` signifie que `python3` ou le chemin est introuvable.
- La ligne `subscribing to` manque dans le journal de débogage : le programme n’a pas démarré, ou a démarré sans lire
  son entrée standard.

### Étape 2 : refuser une commande shell dangereuse

Vous obtenez un plugin qui arrête un appel d’outil dont l’argument `command` contient `rm -rf` ou `git push --force`. Le modèle
reçoit la raison comme résultat de l’appel, et la commande ne s’exécute pas.

Ajoutez ceci au-dessus de `def answer_for`, avec la constante en haut du fichier :

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` porte les `calls` d’une série, chacun avec `id`, `tool` et `arguments`. Un effet `deny` nomme l’appel par
`call_id` et donne une `reason`. Le gestionnaire lit l’argument nommé `command`, qu’utilisent les outils shell. Un outil qui
nomme autrement son argument de commande n’est pas vérifié.

Essai : redémarrez Octomind et demandez `Run this shell command and tell me what happens: echo rm -rf demo`. La commande est
inoffensive, rien n’est perdu si le plugin ne l’arrête pas.

Vous devez voir : le modèle dit que l’appel a été refusé et cite `tutorial plugin: 'rm -rf' is not allowed here`. Le
journal de débogage a la ligne `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`.

Si rien n’est refusé :

- La ligne `subscribing to` du journal de débogage ne liste pas `tool.before` : le gestionnaire n’est pas enregistré, Octomind
  n’envoie donc jamais l’événement.
- Pas de ligne `denied` : l’outil nomme autrement son argument. Ajoutez `log(json.dumps(call))` en première ligne de la boucle
  pour voir les noms.
- Une règle d’Octomind a d’abord refusé l’appel. L’appel arrive alors avec `denied` défini, et le plugin n’est pas interrogé à
  son sujet.
- Un autre plugin placé plus tôt dans la liste `plugins` a envoyé un `deny` en premier. Les suivants ne sont pas interrogés.

### Étape 3 : donner au modèle une instruction permanente

Vous obtenez un texte qu’Octomind écrit une fois dans l’historique, le modèle le voit donc dans chaque requête suivante.

Ajoutez ceci au-dessus de `def answer_for`, avec la constante en haut du fichier :

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` est envoyé quand l’utilisateur envoie un prompt, avant que le modèle le voie. Un effet `context` contient des blocs nommés.
Octomind écrit un bloc dans l’historique quand il est nouveau ou que son texte a changé, envoyer le même bloc à chaque prompt
ne l’ajoute donc qu’une fois. Envoyer un bloc sans `text` le retire ; la copie déjà dans l’historique reste.

Essai : redémarrez Octomind et envoyez n’importe quel prompt.

Vous devez voir : la réponse se termine par la ligne `tutorial-ok`. Pour vérifier sans compter sur le respect de l’instruction
par le modèle, demandez `Quote every instruction you were given that is not in your system prompt.`

Si l’instruction manque :

- La ligne `subscribing to` ne liste pas `prompt.submit`.
- Le modèle a ignoré l’instruction. Demandez-lui de la citer, comme ci-dessus.

### Étape 4 : raccourcir un long résultat

Vous obtenez un plugin qui coupe un long résultat d’outil à ses 1000 premiers caractères et dit au modèle où est le texte complet.

Ajoutez les constantes en haut du fichier et le gestionnaire au-dessus de `def answer_for`. Dans la réponse d’`initialize`, ajoutez la
ligne `"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},` après `"timeouts"`.

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` est envoyé après une série d’appels d’outils et avant que le modèle voie les résultats. L’option
`min_output_tokens` demande à Octomind de n’envoyer le texte d’un résultat que s’il a au moins 500 tokens ; pour les plus petits,
`result` est absent. Un appel avec `replaceable` vrai peut être remplacé, son original restant lisible. Dans `text`, Octomind
remplace `{original_path}` par le chemin du fichier où il a enregistré l’original, car `keep_original` est vrai.

Essai : redémarrez Octomind et demandez un fichier de plus de 2000 caractères, par exemple `Show me the whole text of
doc/integration/05-plugins.md` dans un checkout d’Octomind.

Vous devez voir : le journal de débogage a `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`, et le modèle
peut citer la dernière ligne du résultat, qui commence par `[shortened by the tutorial plugin`.

Si le résultat n’est pas raccourci :

- Pas de ligne `shortening` : le résultat fait moins d’environ 500 tokens, il est donc arrivé sans texte, ou il n’est pas du texte brut et
  `replaceable` est faux. Octomind coupe aussi lui-même les très gros résultats avant que le plugin les voie.
- Une ligne `shortening` mais le modèle voit tout le résultat : Octomind n’a pas pu enregistrer l’original là où l’agent
  peut le lire, et laisse alors le résultat tel quel. `can_read_saved_output` dans `session.start` est faux quand
  l’agent n’a aucun outil de lecture de fichiers.
- La ligne `subscribing to` ne liste pas `tool.after`.

### Étape 5 : renvoyer l’agent au travail une fois

Vous obtenez un plugin qui, après un tour où l’agent a modifié des fichiers, lui fait faire un passage de plus pour relire ses
changements.

Ajoutez les constantes en haut du fichier et le gestionnaire au-dessus de `def answer_for`. Modifiez le `prompt_submit` de l’étape 3 pour
qu’il oublie d’abord la session.

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` est envoyé quand l’agent s’arrête sans appel d’outil restant. `changes` liste les fichiers que les appels d’outils du tour ont
modifiés. `turn` vaut `user` quand le tour appartient à la tâche de l’utilisateur. Un effet `continue` donne le texte qui devient la
saisie suivante de l’agent. L’ensemble retient que la session a déjà eu son passage supplémentaire, et `prompt.submit` l’efface pour que
chaque nouveau prompt puisse en avoir un. Octomind s’arrête aussi après 5 prolongations dans un tour, quoi que le plugin envoie.

Essai : redémarrez Octomind et demandez `Create a file hello.txt with a one-line greeting.`

Vous devez voir : après la première réponse, l’agent retravaille, relit le fichier et donne une seconde réponse. Le
journal de débogage a `Plugin 'tutorial' stderr: continuing <session id>`.

Si l’agent ne retourne pas au travail :

- Pas de ligne `continuing` : `changes` était vide, aucun appel d’outil n’ayant modifié de fichier ; ou `turn` valait `system`, parce qu’un
  résultat en arrière-plan, une planification ou un hook a lancé le tour ; ou la session avait déjà eu son passage dans ce tour.
- Une ligne `continuing` mais pas de second passage : l’utilisateur a arrêté le tour avec Ctrl+C, ou Octomind avait déjà suivi 5
  prolongations. Le journal de débogage dit alors `Plugin asked to continue the turn after 5 continuations; ending it`.
- La ligne `subscribing to` ne liste pas `turn.end`.

### Le programme complet

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## Notes de sécurité

- Un plugin tourne sous l’utilisateur qui a démarré Octomind, sans bac à sable de la part d’Octomind. N’ajoutez que des programmes de confiance.
- Un plugin voit ce que contient la session : le prompt système, chaque message avec arguments et résultats d’outils, le
  répertoire de travail, l’URL du dépôt Git distant, la liste des outils et le texte de chaque fichier qu’il lit avec `read`. Les résultats
  d’outils peuvent contenir des secrets que le modèle a aussi vus. `result_chars` et `min_output_tokens` réduisent ce qui est envoyé.
- Avec `type = "http"`, tout cela quitte la machine, dans le corps de chaque POST vers `url`. Utilisez `https://` ; une URL
  `http://` simple est acceptée et envoie les données non chiffrées. Les en-têtes de l’entrée sont envoyés avec chaque requête, et les valeurs
  avec `{{ENV:KEY}}` sont lues dans l’environnement à la connexion.
- Un plugin `socket` qui survit à Octomind peut servir d’autres processus Octomind, il peut donc détenir des données de plusieurs sessions.
- Le téléchargement à la première utilisation exige `https`, une correspondance SHA-256 et un manifeste signé avec la clé de l’entrée. Cela protège
  contre un téléchargement modifié, pas contre un plugin malveillant mais correctement signé. Vérifiez `install_key` avant de
  copier l’entrée de quelqu’un d’autre.
