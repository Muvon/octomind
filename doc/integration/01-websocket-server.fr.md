# Serveur WebSocket pour des sessions d’agent IA à distance

Le serveur WebSocket d’Octomind lance des sessions d’agent IA à distance depuis clients web, bots et outils d’automatisation, par trames JSON. Ce guide couvre la mise en place du serveur, des exemples de clients et le dépannage.

## Démarrage rapide

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

À la connexion, le serveur envoie une trame d’accueil `status`. Créez ou reprenez votre session, attendez son statut de session, puis
envoyez un prompt. Dans `websocat`, saisissez ces objets JSON sur des lignes séparées :

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

Après `Session created: my-session` ou `Session resumed: my-session` :

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

Une trame `session` prépare la session et démarre la tâche d’arrière-plan qui livre les résultats planifiés et délégués.
`message` et `command` peuvent aussi charger directement une session existante, mais elles n’en créent jamais une absente.

## Démarrer le serveur

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| Option | Défaut | Description |
|------|---------|-------------|
| `TAG` | `default` (`assistant`) | Nom d’agent (par exemple `developer`) ou nom de rôle local |
| `--host` | `127.0.0.1` | Adresse d’écoute |
| `--port`, `-p` | `8080` | Port. `0` choisit un port libre ; la ligne de démarrage `WebSocket server started on ws://<addr>` affiche l’adresse liée |
| `--sandbox` | configuration `sandbox` (`false`) | Restreint les écritures au répertoire de travail courant et à quelques autres chemins comme `~/.local/share`, `~/.npm` et les dossiers temporaires |
| `--allow-origin` | aucune | Origine de navigateur autorisée à se connecter. Répétable |

| Environnement | Description |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | Secret partagé que chaque négociation doit présenter en `Authorization: Bearer <token>` ; non défini = pas d’authentification. Par l’environnement seulement, il n’apparaît donc jamais dans `ps` |
| `OCTOMIND_MEDIA_ROOT` | D’où sont lues les pièces jointes de `message` (défaut `/home/octo/.octomind/media`) |

Sous Unix, confirmez que le processus en marche est Octomind 0.80.2 ou plus récent ; les versions plus anciennes peuvent s’arrêter sur SIGHUP.
Envoyez ensuite `kill -HUP <pid>` au processus serveur après avoir enregistré la configuration. Les connexions restent ouvertes et les tours en cours
gardent leur configuration ; les nouvelles sessions et les tours suivants utilisent les changements acceptés. L’adresse d’écoute, les origines autorisées et
le token de connexion exigent toujours un redémarrage. Voir [rechargement de la configuration](../usage/03-configuration.fr.md#recharger-un-processus-en-marche-unix).

## Authentification

Un programme hôte qui lance le serveur pour son propre usage (une application de bureau, un éditeur) doit définir `OCTOMIND_SERVER_TOKEN` sur un
secret aléatoire propre à l’exécution et l’envoyer à chaque connexion :

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

Une négociation sans le bon token est refusée avec `HTTP 401` avant la trame d’accueil. La vérification `Origin` ci-dessous passe
d’abord : une page de navigateur dont l’origine n’est pas dans `--allow-origin` est refusée avec `403` quoi qu’elle envoie, et une
origine autorisée a toujours besoin du token, sinon elle obtient `401`.

## Origines de navigateur

Le serveur vérifie les origines de navigateur pendant la négociation, car la seule écoute en loopback n’empêche pas une page web
de votre navigateur de se connecter. Une connexion acceptée peut utiliser les outils configurés et lire les réponses de session.

Le serveur refuse donc toute négociation portant un en-tête `Origin` absent de `--allow-origin`, avec `HTTP
403` avant la trame d’accueil :

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

Les origines sont comparées exactement, telles que les envoie le navigateur (schéma, hôte et port ; pas de barre finale). Les clients natifs
(`websocat`, l’exemple Python ci-dessous et les clients configurés sans en-tête Origin) n’envoient aucun en-tête `Origin` et
se connectent sans configuration.

## Une seule identité par processus

Le serveur n’a aucune notion d’utilisateur. Un processus sert une identité : la configuration, les processus des serveurs MCP et les tokens OAuth sont
globaux au processus et partagés par toutes les sessions, tous les appels d’outils de toutes les sessions partent donc avec les mêmes identifiants.
`session_id` n’est qu’un nom, pas un mot de passe : toute connexion peut reprendre n’importe quelle session.

Pour servir plusieurs utilisateurs, lancez un processus par utilisateur et donnez à chacun un `OCTOMIND_DATA_DIR` distinct. Cela sépare
sa configuration, son état OAuth, ses sessions, ses journaux et ses caches sur toutes les plateformes prises en charge. Les médias ont une racine à part, définissez donc
aussi `OCTOMIND_MEDIA_ROOT` sur un hôte partagé. Utilisez des identités système ou des conteneurs séparés quand il vous faut une isolation
du système de fichiers ; le répertoire des sockets d’exécution dépend de l’utilisateur du système, pas de `OCTOMIND_DATA_DIR`.

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## Journalisation

Les journaux sont écrits dans `logs/websocket-debug.log` sous `OCTOMIND_DATA_DIR`. Sans cette surcharge, la racine des données est
`~/.local/share/octomind` sous macOS/Linux et `%LOCALAPPDATA%/octomind` sous Windows. Le fichier est ouvert au démarrage. La configuration
`log_level` vaut `"info"` par défaut ; `RUST_LOG` remplace le filtre de traçage. Le filtre de traçage ramène aujourd’hui
les valeurs non reconnues, dont la configuration `"none"`, à `info` ; utilisez `RUST_LOG=off` pour désactiver le traçage.

```bash
RUST_LOG=debug octomind server
```

Pour configurer la journalisation de débogage de façon persistante, définissez cette clé de premier niveau dans `config/config.toml` sous la racine des données :

```toml
log_level = "debug"
```

## Protocole

La communication utilise des messages JSON sur WebSocket.

### Du client au serveur

**Création de session** (nommée automatiquement) :

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**Création de session** (nommée ou reprise) :

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` est optionnel. Omettez-le pour créer une session nommée automatiquement. Si vous donnez un nom, le serveur reprend la
session sur disque `sessions/<session_id>.jsonl.zst` sous le répertoire de données si elle existe, sinon il crée une nouvelle session
de ce nom. La réponse `status` distingue les deux : `"Session created: <id>"` ou `"Session resumed: <id>"` (un
message `session` ne fait jamais d’appel à l’IA).

`cwd` est optionnel : un répertoire absolu existant dans lequel tourne la session. Tout ce qu’octomind résout depuis le répertoire de travail
le suit (`AGENTS.md`, `.agents/` (garde-fous, compétences, outils) et l’id de projet par lequel les serveurs MCP délimitent leur
état). Il n’est pas stocké avec la session, envoyez-le donc à chaque liaison. Un serveur peut héberger des sessions dans de nombreux
répertoires à la fois ; avec `--sandbox`, les écritures restent confinées au répertoire de lancement du serveur (plus les chemins habituels de données
et temporaires), gardez donc les répertoires de sessions sous lui.

`role` est optionnel : un tag d’agent ou un nom de rôle sous lequel tourne une session **créée** par cette liaison, à la place du rôle du
serveur. Le tag est résolu (et ses serveurs MCP démarrés) pour cette session seulement et y est épinglé ; une reprise ultérieure le
garde. Une session reprise garde le rôle sous lequel elle tourne quoi que dise la liaison ; changez-le avec la commande `role`.
Un rôle qui ne se résout pas renvoie une `error` et ne crée rien.

`engine` est optionnel : un autre programme de développement installé sur la machine du serveur, qui exécute une session
**créée** par cette liaison, par exemple `claude`. Voir [Moteurs externes](#moteurs-externes).

`resume` est optionnel : `{"stream": "<id>", "after": <stream_seq>}` venant d’un client qui lisait la sortie de cette session
et a perdu sa connexion. Voir [Position dans le flux et reprise](#position-dans-le-flux-et-reprise).

`max_cost` est facultatif : une limite de dépense en USD, supérieure à `0`, pour chaque tour séparément. Passé la limite, le tour s’arrête avant
la requête suivante au modèle et son frame `cost` porte `end_reason`. Le `message` suivant reçoit une réponse avec une limite neuve. Pour cette
session, elle remplace `max_request_spending_threshold`. Envoyez-la à chaque bind : un bind sans elle retire la limite. Une requête déjà en cours,
y compris l’exécution d’un agent délégué, n’est pas interrompue.

`skills` est facultatif : noms des skills actives dès le premier message. Refaire le bind avec les mêmes noms les garde actives. Un nom impossible
à charger fait refuser le bind avec `Skill <name> not found`.

Un bind qui se rattache à un tour en cours ne change ni `max_cost` ni les skills. Une session exécutée par un programme externe (champ `engine`)
refuse les deux champs.

`capabilities` est optionnel : ce que ce client implémente. Envoyez-le à chaque liaison.

- `elicitation_v1` : le client répond aux questions des serveurs MCP (voir [Élicitation MCP](#élicitation-mcp) plus bas). Sans
  elle, la session les décline. Elle appartient à la connexion qui possède la sortie de la session.
- `commands_v1` : l’accusé de la liaison liste dans `commands` les commandes slash que la session peut exécuter (voir plus bas).

Une liaison avec `resume` prend la sortie de la session : dès lors, chaque trame produite par la session va à cette
connexion, y compris la suite d’un tour démarré par une autre. Une liaison sans `resume` ne la prend que si aucune connexion
vivante ne la possède (le propriétaire s’est déconnecté) ; sinon la sortie reste où elle est jusqu’à ce que cette connexion envoie un `message`
ou une `command`, dont elle lit alors le tour.

**Annulation** : arrêter le tour en cours de la session :

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

Le serveur lit les trames `cancel` pendant qu’un tour tourne, sur n’importe quelle connexion, et en accuse réception aussitôt. Le tour s’arrête comme
avec Ctrl+C et se termine par sa trame `cost` habituelle, qui porte `"cancelled": true` (pas de trame `error`). Elle arrête aussi
un tour que la session a démarré seule (une planification, un résultat délégué). Sans tour en cours, l’accusé est la seule
réponse.

**Fermeture** : décharger une session de la mémoire du serveur :

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Réponse d’élicitation** : répondre à la question d’un serveur MCP (voir [Élicitation MCP](#élicitation-mcp)) :

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

Un serveur de longue durée garde en mémoire chaque session liée. `close` abandonne la session et tout son état de
portée de session (planifications et travail en arrière-plan compris) et répond par un `status` dont `data` vaut
`{"command_type": "close", "was_loaded": true|false}`. Le journal de session reste sur le disque, une liaison `session` ultérieure la
reprend. Refusée avec une `error` d’occupation tant que la session exécute un tour.

Les trames `message` et `command` exigent une session établie. En envoyer une pour un `session_id` qui n’est ni en mémoire
ni sur disque renvoie :

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

Le serveur ne crée jamais automatiquement une session à partir d’une trame `message` ou `command`.

**Message** : envoyer une saisie utilisateur :

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**Message de commande** : exécuter une commande de session :

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id` est optionnel sur toute trame client. Quand il est présent, le serveur le renvoie dans la trame `ack` immédiate et dans
les erreurs de validation, les clients peuvent donc rattacher les entrées acceptées ou refusées sans s’appuyer sur le seul ordre.

**Message avec pièces jointes** : des médias envoyés hors bande et référencés par un ID opaque :

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` est optionnel. `content` peut être vide s’il y a au moins une pièce jointe. `kind` vaut `image`, `video`
ou `audio`. `id` fait exactement 24 caractères alphanumériques ASCII et n’est jamais interprété comme un chemin : le serveur cherche dans
la racine des médias (`OCTOMIND_MEDIA_ROOT`, défaut `/home/octo/.octomind/media`) le fichier dont le nom commence par `<id>.`. L’auteur
doit enregistrer le fichier sous `<id>.<ext>` (l’extension est requise, à la fois pour la détection du format et pour que
le fichier reste consultable dans une interface de fichiers) et il doit y en avoir exactement un ; aucun résultat ou plusieurs produisent
une erreur. Le fichier doit être un fichier ordinaire (les liens symboliques sont refusés). Avant d’ouvrir un fichier, le serveur vérifie
que le modèle de la session gère la modalité demandée (vision pour `image`, vidéo pour `video`) et sinon rejette tout le
message avec une trame `error`. La lisibilité des pièces jointes `audio` est seulement vérifiée, elles ne sont pas encore
transmises au modèle.

Pour préparer l’exemple d’image, placez un vrai PNG nommé `screenshot.png` dans votre répertoire courant, puis démarrez avec une
racine de médias que vous maîtrisez (le `size` JSON ci-dessus est une métadonnée d’illustration ; le serveur lit le vrai fichier) :

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` est le nom de la commande slash **sans** le `/` initial (voir [Commandes de
session](../reference/02-session-commands.fr.md) pour la liste complète). `args` est optionnel. Le canal de commande n’accepte que
les commandes reconnues : une commande inconnue renvoie une trame `error` ; elle n’est **pas** traitée comme une saisie libre pour l’IA. Utilisez pour cela une
trame `message`.

La commande `done` (`/done`) compresse la conversation et répond par une trame `status` porteuse de données (`"Conversation
compressed"` ou `"Nothing to compress"`). Avec des arguments, elle traite ensuite leur texte réuni comme un message utilisateur
de suivi :

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observer** : faire de la connexion un observateur en lecture seule de toutes les sessions du serveur (voir [Connexions observatrices](#connexions-observatrices)) :

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` est optionnel : un repère par session indiquant où une connexion observatrice antérieure s’est arrêtée de lire. `observe` reçoit
une trame `observing`, pas un `ack`.

### Exécutions simultanées

Une connexion traite une trame client à la fois ; les trames envoyées pendant ce temps attendent et s’exécutent ensuite dans l’ordre. Les
exceptions sont `cancel`, `run_log`, `elicitation_response`, `oauth_response` et `oauth_start` : toutes sont traitées immédiatement, même pendant
une trame en cours.
`run_log` ne prend pas le verrou de la session parente.
D’une connexion à l’autre, un verrou par session refuse un `message` ou une `command` tant que la session traite une autre
demande ou du travail de boîte de réception :

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

L’erreur d’occupation renvoie le `request_id` de la trame refusée (omis si la trame n’en avait pas).

Quand le serveur entier a trop de demandes en cours (voir [Limites de transport](#limites-de-transport)), le message est
`WebSocket server is busy processing another request. Please wait.` et l’erreur porte `"code": "server_busy"`. La
trame refusée n’a pas été exécutée ; renvoyez-la plus tard.

Attendez l’achèvement avant d’envoyer la demande suivante. Les tours d’IA se terminent par `cost`, aussi quand ils échouent (une trame `error`
vient d’abord) ou sont arrêtés ; les commandes se terminent par un `status` contenant `data`, ou par une `error`. `done` avec arguments envoie
son statut de commande avant le tour d’IA de suivi, attendez donc aussi le `cost` de ce tour. Un `message` refusé avant le début
de son tour (session inconnue ou occupée, pièce jointe illisible) se termine par une `error` portant son `request_id`, sans
trame cost. Utilisez des connexions séparées pour du travail simultané sur des sessions différentes.

Un tour ne dépend pas de la connexion qui l’a démarré. Si ce client se déconnecte, le tour continue et ses
trames sont gardées pour la prochaine liaison de la session (voir [Position dans le flux et reprise](#position-dans-le-flux-et-reprise)) ; tant qu’il n’est pas
terminé, les autres trames pour la session reçoivent l’erreur d’occupation. Une connexion à la fois possède la sortie d’une session : celle dont le
`message` ou la `command` a démarré le tour en cours, sauf si une liaison ultérieure l’a reprise (voir `resume` plus haut). Les tours d’arrière-plan
(planifications, résultats délégués) sont diffusés à ce propriétaire, ou seulement gardés quand aucune connexion ne possède la sortie.

### Du serveur au client

Le serveur envoie un `ack` générique avant de distribuer une trame JSON validée, avec ces exceptions : `session` est
suivie de son accusé seulement après la réussite ou l’échec de la liaison, qui peut ainsi indiquer la position dans le flux ; `observe` reçoit `observing` ;
`oauth_response` et `oauth_start` sont traitées immédiatement sans `ack` générique. Un `ack` confirme la réception, pas une exécution réussie :

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

`request_id` et `session_id` sont omis quand l’entrée ne les incluait pas. Un JSON mal formé ou un échec de validation
ne produisent pas d’`ack` ; ils produisent une trame `error`, sauf les demandes `run_log` décodées, dont les échecs de validation
utilisent une réponse `run_log` avec un champ `error`. Si une trame décodée échoue à la validation du protocole, son erreur renvoie `request_id`. Les erreurs d’une trame `message` le renvoient aussi ; certaines erreurs de commande, dont celles de commande inconnue, l’omettent. Les flux de réponses ne
renvoient pas les ID de requête ; la trame `cost` qui ferme un tour `message` le fait (voir Suivi des coûts).

L’`ack` d’une trame `session` porte en plus `capabilities`, omis sur les autres accusés :

- `message_attachments_v1` : les trames `message` peuvent inclure `attachments`.
- `session_control_v1` : le serveur accepte les trames `cancel` et `close` et un `role` de liaison, et renvoie le
  `request_id` d’une demande sur la trame cost qui ferme son tour.
- `run_events_v1` : les exécutions `tap` déléguées ont leur propre flux d’événements en direct et une relecture `run_log`.
- `stream_resume_v1` : la sortie de session porte `stream_seq`, et une liaison peut faire `resume` (ci-dessous).
- `elicitation_v1` : les serveurs MCP peuvent demander une saisie à l’utilisateur en plein appel d’outil (ci-dessous). Un client s’inscrit en listant
  `"capabilities": ["elicitation_v1"]` dans sa liaison `session` ; sinon la session décline toute élicitation.
- `commands_v1` : un client qui la liste dans sa liaison `session` reçoit `commands` sur l’accusé de cette liaison : les commandes slash
  que la session peut exécuter, dans l’ordre de `/help`, chacune `{"name", "description", "hint"?}`. `name` n’a pas de `/` initial et c’est ce que
  porte une trame `command` (les commandes personnalisées sont listées comme `run <name>`). `hint` est la forme de l’argument, comme
  `[provider:model]`, et n’est absent que si la commande ne prend pas d’argument. Les commandes qui agissent sur le terminal de la CLI
  (`copy`, `reply`, `clear`, `new`, `image`, `video`, `analyze`, `exit`) sont exclues. La liste suit la configuration sous laquelle tourne la
  session, lisez-la donc sur l’accusé de chaque liaison. Sans la capacité, l’accusé n’a pas de `commands`.
- `observe_v1` : le serveur accepte une trame `observe` et transforme cette connexion en observateur en lecture seule (voir
  [Connexions observatrices](#connexions-observatrices)). Elle figure aussi dans la trame `observing`.
- `engine_<id>_v1` : une par [moteur externe](#moteurs-externes) installé sur cette machine, par exemple `engine_claude_v1`.
  Elle figure aussi dans la trame `observing`.

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### Nouvelles tentatives auprès du fournisseur

Une trame `retry` signale une requête au modèle échouée pendant que le tour attend de réessayer. `purpose` vaut `main` ou
`compression` (décisions de compression et résumés). `provider` et `model` identifient la requête
envoyée par Octomind ; les alias de proxy comme `octohub:auto` sont résolus en amont. `attempt` compte les nouvelles tentatives à partir
de 1, et `max_retries` exclut la requête d’origine. `reason` est une cause courte comme `HTTP 503`,
`connection error` ou le générique `request failed` ; elle ne contient ni corps de réponse ni identifiants.
Les clients peuvent afficher `message` tel quel. Une trame retry ne termine pas le tour.

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### Position dans le flux et reprise

Une session chargée dans le processus serveur possède un seul **flux** de sortie, identifié par un id hexadécimal opaque qui change au
redémarrage du processus ou quand la session est fermée puis rechargée. Chaque trame produite par la session (`assistant`, `thinking`,
`tool_use`, `tool_result`, `cost`, `status`, `error`, `mcp_notification`, `skill`, `evolution`, `injected`, `retry`, `elicitation`)
porte un `stream_seq` de premier niveau : 1, 2, 3 … par flux, sans trous, y compris les trames produites quand aucune connexion n’est
liée. Les trames qui répondent à une trame client sur cette connexion seulement n’en portent pas : `ack`, `run_log`, le `status` propre à la
liaison, la réponse `close` et les erreurs qui refusent une trame avant le début de son tour (occupation, `Session not found`, mauvaise
pièce jointe, `Internal error`, entrée mal formée ou invalide).
`run_event` garde son propre `seq` par exécution.

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

L’accusé d’une liaison réussie indique le flux et le plus grand `stream_seq` attribué jusque-là (0 s’il n’y en a pas) :

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

L’accusé d’une liaison échouée ne porte ni `stream` ni `stream_seq`. Le serveur garde les trames les plus récentes de chaque flux, jusqu’à 2 MiB
et 4096 trames par flux (les plus anciennes partent d’abord ; la plus récente est toujours gardée, quelle que soit sa taille). Un client qui a perdu sa connexion se relie
avec `"resume": {"stream": "<id>", "after": <last stream_seq it received>}`. Quand le flux correspond, que chaque trame
après ce point est encore gardée et que ces trames tiennent dans une relecture (8 MiB et 4096 trames, la moitié des limites sortantes
de la connexion, une seule trame gardée plus grande n’est donc jamais relue), l’accusé porte `"resumed": true` et ces trames le suivent aussitôt, dans l’ordre et
identiques à l’octet près au premier envoi, avant le `status` de la liaison et toute nouvelle trame ; puis le flux continue en direct,
y compris la suite d’un tour en cours. Sinon l’accusé porte `"resumed": false`, rien n’est relu et le
client recharge son état depuis son propre stockage. `resumed` n’est présent que si la liaison a demandé à reprendre.

Un tour d’IA réussi arrive comme un **flux** de trames : zéro ou plusieurs trames `thinking`, `tool_use`, `tool_result` et
`assistant`, terminées par une trame `cost` finale qui marque la fin du tour.

Un appel `code` (mode code, voir [Outils MCP](../usage/07-mcp-tools.fr.md#appeler-des-outils-externes-depuis-des-scripts-outil-code)) est
suivi d’une trame `tool_use` et d’une trame `tool_result` pour chaque appel d’outil que fait son script, envoyées au début et à la fin de
chaque appel. Leur `tool_id` est `<code tool_id>:<n>`, `n` comptant les appels dans l’ordre où le script les a lancés.

**Réponse de l’assistant :**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` est un champ d’assistant optionnel utilisé par la sortie JSONL des workflows externes ; les réponses de session WebSocket ordinaires
l’omettent.

**Contenu de réflexion** (modèles à réflexion étendue) :

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**Exécutions d’agents délégués (`run_events_v1`) :**

Après la liaison du parent par une trame `session`, chaque connexion qui y est liée reçoit des trames `run_event` pour les
agents `tap(action="run")`. Elles arrivent immédiatement, pendant les tours du parent comme entre eux, y compris après un
`cost` avec `pending_work: true`. Les clients déconnectés n’arrêtent pas l’enregistrement ; reconnectez-vous, liez et demandez une relecture.
La réflexion, le texte et les outils des enfants de tap n’arrivent plus en trames parentes `thinking`, `assistant`, `tool_use` ou
`tool_result` ordinaires. La sortie propre du parent et le retour final de l’agent enfant dans la boîte de réception gardent leur forme.
Les sorties de tap en CLI, JSONL et ACP sont inchangées.

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq` commence à 1 pour chaque ID d’exécution et augmente à chaque événement émis. Reprendre le même ID continue sa
séquence. `event` a l’une de ces formes :

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

Le statut est `running` au lancement et `done`, `failed` ou `cancelled` à la fin. `error` est optionnel. Les événements prompt
contiennent la tâche envoyée à l’enfant au tour initial et à chaque reprise. Les résultats d’outils ne comprennent que les mises à jour finales.
L’usage reflète les métadonnées cumulées `octomind.usage` de l’enfant. Une mise à jour impossible à convertir en événement d’exécution est
journalisée et ignorée ; elle n’arrête pas l’exécution et n’empêche pas les événements suivants d’être diffusés.

Demandez une relecture sans attendre la fin d’un tour parent :

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

Une demande valide reçoit l’`ack` habituel, puis :

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

Tant que l’exécution tourne dans le registre de ce parent, `source` vaut `live`. Les fragments consécutifs d’assistant ou de réflexion sont
fusionnés dans l’instantané. Son tampon est plafonné à 4 MiB de contenu ou 4096 événements par exécution ; les plus anciens sont abandonnés au besoin et
`truncated` devient `true`. Un événement final libère le tampon en direct. Une reprise démarre un tampon neuf pour ce tour.

L’instantané en direct et son `seq` sont capturés de façon atomique avec l’émission des événements. Tant que la relecture est en attente, mettez en tampon
les trames `run_event` qui arrivent pour cette exécution. Installez l’instantané, écartez les trames mises en tampon ou en direct dont `seq <=` le
`seq` de la réponse, puis appliquez dans l’ordre celles de numéro supérieur. Cela évite les trous et les fragments en double même si des événements
arrivent avant la réponse. Avec `truncated: true`, l’instantané omet explicitement un contenu plus ancien.

Sinon, `source` vaut `disk` : le chargeur de session existant lit `<sessions dir>/<run_id>.jsonl.zst`. Les messages stockés d’utilisateur,
d’assistant, de réflexion, d’appel et de résultat d’outil correspondent aux événements équivalents ; les messages système et les marqueurs
sont ignorés. La relecture depuis le disque reflète la conversation restaurée par le chargeur (limites de compression et de restauration comprises),
avec les mêmes limites de contenu et d’événements que les instantanés en direct. Une réponse plafonnée met `truncated: true`.
Les messages d’outils persistés n’ont aujourd’hui pas de champ de réussite, les événements `tool_result` depuis le disque omettent donc `success` ; les clients ne doivent pas
interpréter l’absence comme une réussite. Le statut vient du registre du parent quand il est connu, sinon
`unknown` ; `role` est omis s’il est inconnu. `seq` est la dernière séquence observée d’un enregistrement conservé, ou 0 sans
enregistrement. `request_id` est renvoyé quand il a été fourni. Quand la session a enregistré un usage, un dernier événement `usage` porte ses totaux
(le coût inclut les sous-délégations de l’exécution) ; une session sans usage enregistré n’en émet aucun.

Avec `"summary":true`, la réponse a les mêmes champs mais `events` ne contient que le dernier événement `usage` (vide si aucun n’est
connu) et `truncated` vaut `false`. Les serveurs antérieurs à ce champ l’ignorent et envoient le journal complet.

Les ID d’exécution doivent respecter la forme générée `tap-<role-slug>-<6 lowercase hex digits>`. Les échecs de validation et de relecture utilisent une
réponse `run_log` avec un champ `error`, jamais une trame `error` de niveau tour. Les ID invalides sont refusés sans `ack` ;
les demandes valides reçoivent un `ack` avant la relecture. Les réponses en échec renvoient l’ID de session, l’ID d’exécution et l’ID de requête optionnel,
omettent `role` et ont cette forme :

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

Les réponses réussies omettent `error`. Quand il n’existe ni données en direct ni fichier de session, le message d’erreur est
`run not found: <id>`. Les échecs de relecture ne marquent pas un tour parent ouvert comme échoué.

**Exécution d’un outil :**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**Résultat d’outil :**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**Suivi des coûts** : tous les compteurs et le coût sont cumulés pour la session, pas seulement pour cette demande :

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` est toujours un nombre. Une requête dont le prix est inconnu compte pour `0`, et l’événement porte alors
`unpriced: true`.

`end_reason` n’apparaît que sur un tour arrêté par le `max_cost` du bind. Sa valeur est `cost_limit`.

`pending_work: true` indique que le tour a laissé du travail qui diffusera de lui-même un tour de suivi ; `cancelled: true` indique qu’une
trame `cancel` a arrêté le tour. Les deux sont omis quand ils sont faux.

`request_id` renvoie l’id de la trame client dont ce coût ferme le tour. Les coûts des tours que la session exécute seule (travail injecté
vidé avant un `message`, ou tour de boîte de réception en arrière-plan) n’en portent pas, un client fait donc correspondre exactement la fin de sa demande
au lieu de compter les trames cost. Chaque tour se ferme avec son propre coût : un tour échoué envoie d’abord sa trame `error`,
un tour arrêté par `cancel` n’envoie aucune trame `error`.

**Statut :**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id` et `data` sont tous deux optionnels. Le statut d’accueil à la connexion omet `session_id`. Les statuts d’achèvement de commande
incluent toujours `data`, avec les métadonnées de la commande (pour les commandes simplement traitées) ou le résultat JSON structuré
de la commande (par exemple `mcp list`, `info`). Les clients peuvent ainsi distinguer l’achèvement d’une commande des trames de statut
de connexion et de session.

**Erreur :**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id` n’apparaît que quand le serveur peut associer l’erreur à un ID fourni par le client.

**Notification MCP :**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` est optionnel et apparaît quand un token de progression MCP peut être associé à un appel d’outil.

**Cycle de vie d’une compétence :**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**Cycle de vie d’évolution d’un comportement fondé** (la trame est toujours définie, mais le code octomind actuel ne la produit pas) :

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

L’évolution est un événement dédié plutôt qu’un `status` avec `data`, car les clients existants traitent les statuts porteurs de données
comme des achèvements de commande.

**Message injecté** : un message ajouté à la session par autre chose que l’utilisateur, émis juste avant que l’IA
le traite :

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` vaut l’un de : `schedule`, `monitor`, `background_job`, `tap_run`, `skill`,
`skill_validator`, `inject`, `webhook`, `guardrail_hook`, `guardrail_validator`.

Une fois une session chargée (par une liaison, ou par un `message` ou une `command` pour une session sur disque), le serveur fait tourner pour elle
un moniteur en arrière-plan, jusqu’à son déchargement (`close`, `/exit`). Il surveille la boîte de réception de la session (planifications,
agents en arrière-plan, webhooks, résultats délégués). Ils se déclenchent **de façon asynchrone, sans aucun prompt utilisateur**, et produisent
des trames `injected` suivies du flux habituel `thinking`/`tool_use`/`tool_result`/`assistant`/`cost`. Le moniteur
appartient à la session, pas à une connexion : une planification temporelle ou sur inactivité, ou un résultat délégué qui arrive après la déconnexion de
tous les clients, s’exécute quand même et ses trames vont dans le flux de la session. Un client qui se lie plus tard avec `resume`
les lit ; un [observateur](#connexions-observatrices) les reçoit en direct. Les clients doivent traiter les trames du serveur arrivant à tout
moment, pas seulement en réponse directe à un `message`.

#### Élicitation MCP

Quand un serveur MCP envoie `elicitation/create`, un client lié avec `elicitation_v1` reçoit une trame
`elicitation`. `params` est la requête propre à MCP, inchangée (`"mode":"form"` avec `message` et `requestedSchema`, ou le mode URL).
`tool_id` est présent quand la question appartient à un appel d’outil connu.

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

Répondez par une `elicitation_response` portant le même `id` et le résultat propre à MCP (`action` vaut `accept`, `decline` ou
`cancel` ; `content` accompagne `accept`) :

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

La réponse reçoit son accusé et est appliquée aussitôt, même pendant que le tour de la session tourne. Un `id` sans question en attente
(déjà répondue, ou appel d’outil terminé) reçoit une trame `error` renvoyant le `request_id` de la réponse, avec
`"code": "elicitation_gone"` ; comparez le code, car des proxys peuvent réécrire le texte d’erreur :

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

La connexion qui possède la sortie de la session répond aux questions (voir `resume` plus haut), quand sa dernière liaison
listait `elicitation_v1` ; sinon la session les décline. Quand une connexion capable prend la sortie, le
serveur renvoie chaque trame `elicitation` sans réponse après l’accusé de la liaison et les trames reprises, les clients dédoublonnent donc par
`id`. Une question se termine (réponse `cancel`) quand son appel d’outil se termine, quand aucune connexion vivante ne possède plus la
sortie ou quand la session est fermée. Un client doit fermer tout formulaire ouvert à l’arrivée de la trame `cost` du tour.

#### OAuth MCP dans le navigateur

Une API de confiance active cela pour la connexion WebSocket propriétaire sur sa liaison de session :

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

Passez la véritable URL de retour du navigateur : HTTPS, ou HTTP en loopback pour le développement local. Identifiants, chaîne de requête et fragment
ne sont pas autorisés. N’utilisez pas une redirection choisie par un navigateur non fiable. Gardez-la inchangée en reliant la session
chargée. Sans la capacité, le comportement de connexion existant est inchangé.

Une demande, y compris d’un tap imbriqué, est envoyée à chaque connexion qui a lié la session principale avec `oauth_v1`, quelle que soit celle qui possède sa sortie, et chacune peut répondre. Ouvrez `url` telle quelle ;
`via` est optionnel et identifie l’exécution de tap d’origine quand elle est connue.

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

Répondez au démarrage ou pendant un tour actif avec le state renvoyé et exactement un des deux `code` et `error`. Pour passer,
envoyez `"error":"access_denied"` et le state de l’URL de la demande. Quand il n’y a personne à qui demander, envoyez
`"error":"interaction_required"` : le travail continue sans le serveur et la tentative se termine en `cancelled`.

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

Les statuts de résultat sont `connected`, `cancelled`, `failed` et `expired`. La tentative attend jusqu’à cinq minutes.
Les réponses OAuth mal formées, invalides, au mauvais state, déjà consommées ou expirées reçoivent une
`error` privée de code `oauth_gone` sur le socket qui répond, sans consommer de demande en attente.
Son `request_id` est l’`id` OAuth de la réponse, pas un ID de tour. Il est omis sauf si
l’ID fait 1 à 128 lettres ASCII, chiffres, points, tirets bas ou traits d’union.
Pendant une déconnexion, l’autorisation utilise toujours la route de navigateur négociée et attend un propriétaire capable.
Un propriétaire capable qui se relie reçoit les demandes sans réponse et jusqu’à 32 résultats des 60 dernières secondes.
Dédoublonnez par `id` ; un résultat renvoyé ne contient que la session, l’ID de demande, le nom du serveur et le statut. Ces trames privées ne sont
pas dans la relecture de flux, ni écrites dans les journaux de chat ou de tap, ni envoyées aux observateurs. PKCE et l’échange de token restent dans la
tentative d’origine ; les tokens ne transitent jamais par ce protocole.

L’utilisateur peut aussi se connecter plus tard, sans tour en cours. Conservez `server` et `resource` (l’adresse du serveur MCP,
optionnelle) de la demande, et envoyez-les avec un `id` de votre choix quand l’ack de liaison liste `oauth_start_v1` :

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

Aucun modèle n’est appelé. Le serveur répond par une `oauth_request` portant votre `id`, puis par son `oauth_result` ; si un token
valide existe déjà, seul le résultat arrive. Si une demande pour le même serveur attend encore, c’est elle qui est renvoyée,
sous son propre `id`. Le tour suivant de la session trouve les outils du serveur. Une `error` de code `oauth_unavailable`,
avec votre `id` comme `request_id`, signifie que la connexion ne peut pas commencer ici : la trame est invalide, la session
n’est pas chargée, ou cette connexion ne l’a pas liée avec `oauth_v1`.

#### Moteurs externes

Une session peut être exécutée par un autre programme de développement au lieu d’octomind lui-même. Ce programme travaille avec sa
propre connexion, ses propres modèles et ses propres outils. [Moteurs externes](06-outside-engines.fr.md) contient un client complet, la connexion de chaque
programme et les différences entre eux. Nommez le programme dans `engine` à la création de la session :

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | Programme | Commandes qui doivent être dans le `PATH` |
|----------|---------|--------------------------------|
| `octomind` (aussi en son absence) | octomind lui-même | aucune |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi, pas sous Windows | `pi-acp` et `pi` |

Une session garde pour toujours son moteur et son `cwd`. Envoyez le même `engine` à chaque liaison : une liaison qui l’omet ou en
nomme un autre est refusée. Le programme a un accès complet à la machine et ne demande jamais d’autorisation. octomind ajoute à
ses instructions le texte `system` du rôle et lui propose les outils des serveurs MCP du rôle, mais aucun des outils propres à
octomind.

Les trames sont celles décrites plus haut, avec ces différences :

- `cost` porte les tokens que le programme indique. `session_cost` vaut toujours `0`, car la personne paie l’éditeur du programme.
- Quand le programme commence un tour de lui-même, par exemple après la fin d’une commande en arrière-plan, une trame `injected`
  avec `source_kind` `background_job` l’ouvre.
- Pendant un tour, un `status` sans `data` arrive chaque minute, même si le programme se tait.
- Une question du programme à la personne est une trame `elicitation`.
- Les seules commandes sont `model` et `effort`. Dans la réponse, `new_model` est l’identifiant de modèle du programme, vide tant
  que le programme utilise son modèle par défaut. Après le `cost` d’un tour, un statut `model` dit quel modèle a répondu, si c’est
  une nouveauté.

Le programme démarre avec le premier message. Le serveur arrête celui qui est inactif depuis le plus longtemps quand la mémoire de
la machine n’en permet pas davantage, et arrête aussi un programme qui ne réagit pas à `cancel` en cinq secondes. Le message suivant
continue la conversation à partir des fichiers du programme.

Les erreurs d’une telle session portent un `code`. Une erreur pendant un tour est suivie de son `cost`, comme d’habitude.

| `code` | Signification |
|--------|---------|
| `engine_unavailable` | octomind ne connaît pas ce moteur, ou son programme n’est pas installé |
| `engine_sign_in` | La personne doit se connecter dans le programme ou lui donner une clé |
| `engine_limit` | Le compte de la personne chez l’éditeur du programme est épuisé |
| `engine_session_lost` | Le programme n’a plus cette conversation |
| `engine_failed` | Tout le reste, avec les mots du programme |

#### Connexions observatrices

Un observateur enregistre ce que font les sessions du serveur sans en piloter aucune : une seule connexion observatrice voit la
sortie de toutes les sessions, y compris les tours qui tournent sans client lié. Envoyez `observe` une fois, avant que la connexion ne lie
une session (après une liaison, elle est refusée avec `observe must come before any session bind on a connection`, car une
connexion qui possède la sortie d’une session ou répond à ses questions ne peut pas cesser de le faire) ; la connexion est observatrice
pour toute sa durée de vie. Toute autre trame client dessus (`session`, `message`, `cancel`, un second `observe`, …) reçoit
`{"type":"error","message":"observer connections are read-only"}` et la connexion reste ouverte. Un observateur ne possède jamais la
sortie d’une session, ne répond jamais aux élicitations et ne compte pas comme client lié. N’importe quel nombre d’observateurs peut se
connecter ; chacun reçoit tout.

Les trames que le serveur envoie à un observateur :

1. `observing`, toujours en premier, avec les mêmes `capabilities` qu’un accusé de liaison (`observe_v1` compris) :

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. Pour chaque flux ouvert sur le serveur, `stream_open`, puis la relecture de ce flux. Un flux qui s’ouvre plus tard (une session
   est chargée) envoie `stream_open` avec `last_seq` 0 et `gap` faux avant sa première trame :

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`, pour chaque trame numérotée par un flux de session, relue ou en direct. `frame` est la trame exacte que lit un client
   lié, `stream_seq` compris :

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`, quand la session est déchargée (`close`, `/exit`). La recharger ouvre un nouveau flux :

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

Les trames d’une session arrivent dans l’ordre, et la relecture rejoint les trames en direct sans trou ni doublon. La relecture
vient de la même réserve de 2 MiB qu’utilise une liaison `resume` :

- Un repère pour la session avec le **même** `stream` rejoue les trames gardées dont `stream_seq` est supérieur à `after`.
  `gap` vaut `true` quand la plus ancienne trame gardée a un numéro au-dessus de `after + 1` : la réserve a abandonné des trames que l’observateur
  n’a jamais vues, notez donc que la sortie entre `after` et le premier `stream_seq` rejoué est perdue.
- Sans repère, ou avec un repère d’un autre `stream` (session rechargée ou serveur redémarré), toutes les trames gardées sont
  rejouées. `gap` vaut `true` quand le plus ancien `stream_seq` gardé est supérieur à 1.

Un `observe` rejoue au plus 8 MiB et 4096 trames en tout, la moitié des limites sortantes de la connexion, la relecture tient donc
toujours. Un flux dont les trames ne tiennent pas ne rejoue que les plus récentes et met `gap` à `true` (comme un flux qui n’en
reçoit aucune). Les trames écartées ne sont pas rejouées ensuite : notez la plage comme perdue, exactement comme pour les trames abandonnées par la réserve. Une
seule trame gardée plus grande que tout le budget n’est donc jamais rejouée à un observateur.

Un observateur a les mêmes limites sortantes que toute connexion. Celui qui ne suit pas est déconnecté ; il se reconnecte avec
ses repères. Les trames qui répondent à une trame client (`ack`, `run_log`, statuts de liaison) appartiennent à la connexion qui a
envoyé la demande et ne sont jamais observées.

## Exemples de clients

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

Installez d’abord la dépendance du client :

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## Questions fréquentes

| Symptôme | À vérifier |
|---------|---------------|
| La négociation du navigateur renvoie 403 | Démarrez avec `--allow-origin` correspondant à l’origine exacte de la page, comme ci-dessus. |
| Un `ack` arrive mais aucun texte d’assistant | Une commande se termine par `status.data` ; traitez aussi les trames `error` finales. |
| La session est occupée | Attendez la fin sur l’autre connexion ou la fin du travail en arrière-plan. |
| La pièce jointe est absente ou non prise en charge | Vérifiez la racine des médias configurée, le nom de fichier à ID unique et la modalité gérée par le modèle. |
| Des événements arrivent alors que l’interface est inactive | Le travail de boîte de réception produit des flux non sollicités ; continuez à recevoir les trames. |
| La question d’un outil MCP est déclinée | Liez avec `"capabilities": ["elicitation_v1"]` et répondez aux trames `elicitation`. |
| Un envoi binaire est refusé | Envoyez des trames texte JSON ; stockez les médias hors bande et envoyez des références de pièces jointes. |

Le serveur n’a pas de TLS. `OCTOMIND_SERVER_TOKEN` authentifie chaque client ; sans lui, tout processus local peut se connecter.
Utilisez un proxy TLS authentifié pour un déploiement à distance et une limite de processus par identité.

## Validation

- `message.session_id` et `command.session_id` doivent être des chaînes non vides ; `session.session_id` est optionnel et est
  transmis à la mise en place de la session quand il est présent
- `session_id` doit être un nom simple : tout ce qui contient `/` ou `\`, ainsi que les noms `.` et `..`, est refusé

- `content` doit être non vide sauf si le message porte au moins une pièce jointe
- `request_id` est optionnel, mais s’il est fourni il doit être non vide et ne pas dépasser 256 octets
- Le `content` d’un message est limité à 10MB
- L’`id` d’une pièce jointe doit faire exactement 24 caractères alphanumériques ASCII
- Les commandes doivent être des chaînes non vides (sans `/` initial)
- Les `args` d’une commande sont optionnels
- `session.cwd`, s’il est présent, doit être le chemin absolu d’un répertoire existant
- `session.role`, s’il est présent, doit être non vide
- `session.resume`, s’il est présent, exige un `stream` non vide et un `after` numérique
- `cancel.session_id`, `close.session_id` et `run_log.session_id` doivent être non vides
- `elicitation_response.session_id` et `elicitation_response.id` doivent être non vides ; `result.action` vaut `accept`,
  `decline` ou `cancel`
- `run_log.run_id` doit être un ID d’exécution de tap généré

Une trame JSON mal formée renvoie une `error` dont le message commence par `Invalid JSON:` et la connexion **reste ouverte** ;
il en va de même pour les échecs de validation, les clients peuvent donc se reprendre et continuer d’envoyer.

### Limites de transport

Indépendamment de la validation du contenu, la couche de transport impose :

- **Taille maximale de trame et de message : 10MB.** Les trames et messages plus grands sont refusés par la couche WebSocket.
- **Entrées en attente : 256 trames ou 10 MiB par connexion.** Une entrée en excès reçoit une erreur avec son `request_id` quand il est
  fourni. Les trames déjà en file gardent leur ordre ; l’annulation et les réponses d’élicitation restent possibles.
- **File sortante : 8192 trames en tampon ou 16 MiB par connexion**, la limite en octets couvrant aussi la trame en cours d’écriture. Un client
  qui dépasse l’une ou l’autre est déconnecté ; son tour en cours continue et garde la sortie pour la reprise du flux.
- **64 connexions ouvertes**, avec un délai de négociation de 10 secondes. Les connexions suivantes attendent de la capacité. Une connexion
  qui se ferme pendant un tour libère sa place avant la fin du tour.
- **64 demandes en cours.** Un message, une commande ou la préparation d’une session compte jusqu’à sa fin, même si son client se
  déconnecte. Une fois la limite atteinte, toute nouvelle demande est refusée avec `server_busy`. Lier une session déjà chargée reste
  possible, sauf si c’est sa première liaison avec `oauth_redirect_uri`.
- **128 sessions chargées.** Les sessions existantes peuvent se reconnecter à pleine capacité. En charger une autre exige une trame `close` pour
  une session inactive ; la seule déconnexion garde l’état de session et les retours en arrière-plan disponibles.
- **Les trames non masquées sont refusées.** Selon la spécification, les trames client doivent être masquées ; les clients standard le font automatiquement.
- **Ping/Pong :** le serveur répond aux trames `Ping` des clients par `Pong` pour garder la connexion en vie, aussi pendant qu’un
  tour tourne.
- **Close :** à une trame `Close` d’un client, le serveur répond par sa propre trame de fermeture avant la fin du socket.

Les processus d’agent WebSocket et ACP utilisant le même répertoire d’exécution du système partagent un seul propriétaire du modèle d’embeddings. Les autres
processus se connectent à ce propriétaire sans charger de poids. Le cache de vecteurs de chaque processus contient au plus 8192 vecteurs ;
le service admet 16 clients simultanés, borne les lignes de protocole à 8 MiB et découpe les requêtes en lots de 256 textes.
Si un propriétaire quitte, un client réélit sur un échec de transport et resoumet une fois l’inférence en lecture seule.

## Voir aussi

- [Protocole ACP](02-acp-protocol.fr.md) : autre transport, par stdio.
- [Source du protocole](../../src/protocol.rs) et [source du serveur](../../src/websocket/server.rs).
- [Options de la CLI](../../src/commands/server.rs), [chemins](../../src/directories.rs) et [filtre de
  journalisation](../../src/logging/tracing_setup.rs).

- [Sortie structurée](../usage/11-structured-output.fr.md) : le mode de sortie JSONL partage ce même schéma `ServerMessage`.
- [Commandes de session](../reference/02-session-commands.fr.md) : les commandes utilisables sur le canal `command`.
