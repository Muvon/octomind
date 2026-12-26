# Protocole ACP : faire tourner Octomind en agent Agent Client Protocol

L’Agent Client Protocol (ACP) permet à Octomind d’être un sous-agent JSON-RPC par stdio, pour les éditeurs et la délégation d’agent à
agent.

Sur cette page, Octomind est l’agent qu’un autre programme exécute. Pour le sens inverse, où Octomind exécute Claude Code, Codex et d’autres programmes pour votre application, voir [Moteurs externes](06-outside-engines.fr.md).

ACP fournit :

- la communication JSON-RPC par stdio
- l’exécution d’outils avec des résultats diffusés
- la prise en charge des commandes slash (ensemble annoncé) plus une méthode programmatique de [commande d’extension](#commandes-dextension)
- l’injection de serveurs MCP depuis l’hôte (Stdio/HTTP)
- la gestion du cycle de vie des sessions
- la remontée hors bande de [l’utilisation des tokens et des coûts](#canal-annexe-pour-les-coûts-et-les-tokens) par `_meta`

## Démarrer un agent ACP

```bash
octomind acp --name editor-session
```

| Option | Description |
|------|-------------|
| `TAG` | Nom d’agent ou de rôle. Omettez-le pour `default` (valeur livrée `assistant`). |
| `--readonly` | N’offre et n’exécute que les outils dont l’annotation MCP `readOnlyHint` est vraie ; un outil sans indice compte comme modifiant. Une session en lecture seule ne peut pas déléguer. Le mode est fixé pour la session et restauré à la reprise. |
| `--name`, `-n` | Nom de session préféré pour le prochain `new_session` |
| `--resume`, `-r` | Reprendre une session précise par son nom au `new_session` |
| `--resume-recent` | Reprendre au `new_session` la session la plus récente du répertoire courant |
| `--model`, `-m` | Remplacer le modèle de toutes les sessions |
| `--effort` | Remplacer l’effort de raisonnement de toutes les sessions : `none`, `low`, `medium`, `high`, `xhigh` ou `max` |
| `--sandbox` | Restreindre les écritures de fichiers au répertoire de travail courant et à quelques autres chemins comme `~/.local/share`, `~/.npm` et les dossiers temporaires |

L’agent lit les messages JSON-RPC sur stdin et écrit les réponses sur stdout. Une fois initialisé, le moteur ACP envoie
ses diagnostics dans des fichiers sous le répertoire de données :

| Fichier | Contenu |
|------|----------|
| `acp-debug.log` | Sortie de traçage de la session ACP (réglée par `RUST_LOG` ou la configuration `log_level`) |
| `acp-errors.jsonl` | Collecteur d’erreurs JSONL structuré pour l’analyse programmatique des erreurs de protocole |
| `acp-init-errors.log` | Fichier de repli pour les échecs survenant *avant* que la journalisation soit active (initialisation du traçage ou du collecteur d’erreurs). Écrit directement, sans mise en forme. |

Le répertoire de données est `OCTOMIND_DATA_DIR`, ou `~/.local/share/octomind` sous macOS/Linux et `%LOCALAPPDATA%/octomind` sous
Windows ; les fichiers ci-dessus se trouvent dans son répertoire `logs/`. Réservez stdout exclusivement au JSON-RPC. Capturez stderr à part,
car les échecs de la CLI et du démarrage peuvent y écrire avant le début de la journalisation ACP.

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

Sous Unix, confirmez que le processus en marche est Octomind 0.80.2 ou plus récent ; les versions plus anciennes peuvent s’arrêter sur SIGHUP.
Envoyez ensuite `kill -HUP <pid>` au processus ACP après avoir enregistré la configuration. La connexion stdio reste ouverte et le
travail en cours continue. Les nouvelles sessions et le tour suivant utilisent les changements acceptés. Une session existante reçoit une mise à jour de
réflexion de l’agent quand elle applique le [rechargement](../usage/03-configuration.fr.md#recharger-un-processus-en-marche-unix) ; cherchez dans le journal ACP
les rechargements refusés.

> Le serveur WebSocket et l’agent ACP partent des mêmes événements internes, les appels d’outils portent donc les mêmes informations.
> ACP les envoie sous forme de notifications `session/update`. Voir [Serveur WebSocket](01-websocket-server.fr.md) pour les événements.

Par exemple, reprenez une session nommée et remplacez son modèle :

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

Ou reprenez la session la plus récente du répertoire fourni par l’hôte :

```bash
octomind acp --resume-recent --sandbox
```

## Injection de serveurs MCP

Les hôtes peuvent injecter des serveurs MCP supplémentaires à la création d’une session (`session/new` ou `session/load`). Les serveurs injectés
deviennent disponibles à cette session aux côtés de ses serveurs configurés, les éditeurs peuvent ainsi fournir à l’IA des outils propres au projet (par exemple
des serveurs de langage, des bases de données de projet).

Sémantique de l’injection :

- **Transports** : les serveurs `Stdio` et `HTTP` sont acceptés (délai codé en dur à 30 s, filtre d’outils par serveur vide ; les filtres
  d’outils du rôle s’appliquent toujours). `SSE` et les transports inconnus sont ignorés en silence avec une ligne de journal.

- **Par session** : l’injection ne modifie ni votre fichier de configuration ni la configuration de base. Les processus MCP et le registre d’outils restent
  partagés dans le processus de l’agent, cela ne sépare donc ni les identifiants ni les processus.

- **Dédoublonnés par nom** : un serveur dont le nom est déjà présent n’est pas ajouté de nouveau.
- **Champs ignorés** : les `env` des Stdio injectés et les `headers` HTTP ne sont pas recopiés dans la configuration de serveur d’Octomind. Placez
  plutôt les identifiants dans l’environnement de l’agent ou dans le serveur MCP configuré.

Pour un serveur MCP HTTP existant qui écoute en local, la charge de création est :

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## Déroulé du protocole

Chaque étape est étiquetée avec qui agit : **(hôte)** = l’éditeur ou client parent, **(agent)** = Octomind.

1. **(hôte)** Démarre `octomind acp [TAG]` en sous-processus.
2. **(hôte → agent)** `initialize` : l’hôte envoie ses capacités ; l’agent répond avec `ProtocolVersion::LATEST`, ses
  capacités, son identité et un marqueur d’extension `octomind.dev` (voir [Capacités de l’agent](#capacités-de-lagent)).

3. **(hôte → agent)** `authenticate` : nécessaire seulement quand un prompt échoue avec `auth_required` (`-32000`), ce qui arrive
  quand le modèle de session est `octohub:*`, que `OCTOHUB_API_KEY` n’est pas défini et que `OCTOHUB_API_URL` ne pointe pas vers un
  hub auto-hébergé. Sans connexion, les sessions s’ouvrent et les commandes slash fonctionnent quand même ; seuls les prompts destinés au modèle sont
  refusés. `initialize` annonce une méthode, `octomind-login` ; `authenticate` avec cette méthode ouvre le navigateur pour le
  flux d’appareil `octomind login` et revient une fois le code confirmé. Les autres fournisseurs prennent leurs identifiants dans l’environnement
  ou la configuration de l’agent.

4. **(hôte → agent)** Création de session : `session/new` démarre une session neuve ; `session/load` reprend depuis le disque un id de session
  précis. Voir les [détails de création de session](02-acp-protocol.fr.md) pour la différence de comportement.

5. **(hôte ↔ agent)** Échange de messages : l’hôte envoie `session/prompt` ; l’agent diffuse les réponses en notifications `session/update`.

6. **(agent → hôte)** Exécution d’outils : l’agent annonce les appels en mises à jour `ToolCall` et diffuse les résultats `ToolCallUpdate`.

7. **(hôte → agent)** Annulation : l’hôte envoie `session/cancel` ; le prompt en cours renvoie `StopReason::Cancelled`.
8. **(hôte)** Arrêt : fermez stdin après votre dernière requête. L’agent attend le travail fini en arrière-plan et les
  tours de boîte de réception qui en résultent avant de fermer stdout et de rendre la main. Continuez de lire stdout jusqu’à EOF. Il n’y a pas de RPC
  d’arrêt dédiée.

### Exemple d’échange de messages

Utilisez ce client Python depuis le répertoire de votre projet. Il démarre l’agent, attend chaque réponse, affiche les mises à jour et
utilise l’ID de session renvoyé. Chaque ligne porte un objet JSON en UTF-8. Gardez stdin ouvert tant que des réponses
sont attendues.

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

Pour les exemples de charges suivants, remplacez `editor-session` par le `sessionId` renvoyé par la requête de création de votre hôte.
Pour reprendre cette session enregistrée, envoyez :

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

Mettez dans `cwd` le répertoire de projet absolu que la session doit utiliser.

### Canal annexe pour les coûts et les tokens

La variante ACP standard `UsageUpdate` n’est pas utilisée. L’utilisation des tokens et du coût est livrée hors bande sous forme d’une
notification `SessionInfoUpdate` portant un objet `octomind.usage` dans le `_meta` de la notification :

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` compte les requêtes dont le prix est connu. L’objet porte aussi `"unpriced": true` quand le prix d’une requête est inconnu, pour
qu’un agent parent sache que le montant est incomplet.

Après un prompt d’IA normal, l’agent émet aussi des métadonnées de notification :

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified` n’est vrai que quand un plugin a déclaré le travail vérifié à la fin de son dernier tour ; sans aucun
plugin il vaut false, et avec des plugins sans verdict il est omis. Ce n’est pas la preuve que chaque exigence de la tâche est satisfaite. `octomind.pending_work` signale
un travail asynchrone en cours et figure aussi dans le `_meta` du résultat de prompt réussi ; `end_turn` seul ne signifie pas que
le travail en arrière-plan est terminé. Le moniteur de boîte de réception émet aussi ce champ après avoir vidé son travail, un client qui garde
l’entrée ouverte peut donc observer le moment où ce travail devient inactif.

Les clients qui préservent le `_meta` d’ACP peuvent lire cette extension ; ceux qui l’écartent reçoivent toujours les mises à jour de session
normales, mais pas cette charge d’utilisation.

L’objet `_meta` `octomind.evolution` est toujours défini pour les changements de cycle de vie d’un comportement fondé, avec les champs action/id/name/kind/state/scope,
mais le code octomind actuel ne produit pas ces événements.

### Création de session : `new_session` ou `load_session`

Les deux appels font tourner la session en mode de sortie `websocket`, fusionnent les serveurs MCP injectés par le client (voir [Injection de serveurs
MCP](#injection-de-serveurs-mcp)) et lancent un [moniteur de boîte de réception en arrière-plan](#moniteur-de-boîte-de-réception-en-arrière-plan). Ils diffèrent
par la façon de choisir la session :

- **`session/new`** crée une session neuve et, au **premier** appel, consomme les surcharges CLI à usage unique `--name` /
  `--resume` / `--resume-recent`. Après ce premier appel, ces surcharges reviennent aux valeurs par défaut ; les appels `session/new`
  suivants les ignorent.

- **`session/load`** reprend toujours l’id de session précis fourni par le client, lu sur le disque. Il ne touche pas
  aux surcharges à usage unique.

La valeur de `--model` s’applique à **toutes** les sessions créées ou chargées pendant la vie de l’agent.

### Contenu du prompt

Les blocs de contenu de `session/prompt` sont traduits ainsi :

- Les blocs **texte** et les textes de ressources sont joints par des sauts de ligne dans leur ordre d’origine.
- Les **ressources textuelles intégrées** (dont les fichiers mentionnés avec @ par l’éditeur) deviennent des blocs délimités étiquetés par leur URI.
- Les **liens de ressources** à URI locales `file://` ne sont lus comme texte UTF-8 que si leur chemin canonique est à l’intérieur du
  répertoire de travail de la session. Les traversées et liens symboliques vers l’extérieur sont refusés. Les URI non prises en charge, les fichiers absents,
  les répertoires et l’UTF-8 invalide produisent une courte note dans le prompt au lieu d’être abandonnés en silence.
- Les blocs **image** sont tous joints comme pièces jointes image en base64 en ligne (avec le `mimeType` de chaque bloc).
- Les blocs **ressource** portant une ressource blob de type MIME `video/*` sont joints comme vidéo (ACP n’a pas de bloc
  vidéo natif). Toutes les vidéos sont conservées, dans l’ordre. L’audio et les autres ressources blob sont ignorés.

Le texte intégré et lié partage un seul budget par prompt : `mcp_response_tokens_threshold`, le même plafond de tokens que chaque résultat
d’outil (défaut `20000` ; `0` le désactive). Le texte au-delà est coupé avec un avis, et la lecture des fichiers s’arrête au
budget restant. Les blocs de texte ordinaires et les pièces jointes médias ne sont pas tronqués.

Pour joindre une vraie image ou vidéo locale, indentez ce code dans le bloc `try` du client Python, avant `finally`
(choisissez un modèle gérant la modalité) :

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

Les prompts faits seulement de ressources sont traités normalement. Si le prompt n’a aucun contenu pris en charge, l’agent renvoie aussitôt
`StopReason::EndTurn`.

## Cas d’usage

### Intégration dans un éditeur

Pour les configurations de lancement des éditeurs, voir [Intégration dans les éditeurs](../usage/12-editor-integration.fr.md).

> Note de compatibilité : l’utilisation et les données d’extension passent par le `_meta` d’ACP. Les clients qui le transmettent les voient ;
> ceux qui le retirent fonctionnent quand même mais n’affichent pas ces champs.

### Délégation d’agents

Pour une exécution de tap, Octomind joue le rôle de **client ACP** :

1. Fixe le manifeste choisi au nouvel ID d’exécution et démarre un agent ACP avec cette liaison. Un rôle de configuration locale ne peut pas remplacer le manifeste choisi.
2. Envoie `initialize` (avec `protocolVersion: 1`) ; il n’appelle **pas** `authenticate`.
3. Envoie `session/new` avec une liste `mcpServers` vide.
4. Envoie `session/prompt` portant la tâche en un seul bloc texte.
5. Accumule le texte de chaque `agent_message_chunk` dans le résultat et transmet les événements `session/update` intermédiaires
  (réflexion, appels d’outils, résultats) au collecteur de notifications du parent, pour que l’utilisateur voie la progression du sous-agent en
  direct.

6. Attend le travail asynchrone en cours quand `octomind.pending_work` est vrai, puis renvoie le texte accumulé (en faisant remonter toute
  erreur de `session/prompt` au lieu d’une chaîne vide).

`initialize` a un délai de 30 secondes : un agent y répond dès qu’il connaît son rôle. `session/new` n’a pas de limite
fixe, car il démarre les serveurs MCP du rôle et chacun a son propre `timeout_seconds` ; l’attente prend fin quand
l’agent répond, quitte ou que l’exécution est annulée. Les binaires ACP personnalisés doivent répondre aux deux requêtes avant de pouvoir recevoir
la tâche.

L’agent d’une exécution de tap, et d’une entrée `[[commands]]` dont la `command` est `octomind acp <role>`, tourne dans
le processus de la session : sur son propre thread, avec les mêmes messages ACP envoyés par un pipe en mémoire au lieu de stdio.
Aucun processus ne démarre, et les serveurs MCP que la session fait déjà tourner sont réutilisés. Un processus enfant est tout de même démarré quand
il verrait quelque chose que le processus de la session ne voit pas :

- la commande nomme un autre programme, ou un binaire octomind sous un autre nom de fichier ;
- l’agent est en bac à sable (`--sandbox`, ou `sandbox = true` dans sa configuration) ou démarré avec `--resume-recent` ;
- son `workdir` n’est pas le répertoire dans lequel tourne le processus de la session, il chargerait donc un autre `.env` ;
- son rôle configure un serveur MCP qui tourne déjà dans le processus de la session sous le même nom avec une autre
  commande, URL ou un autre environnement ;
- un autre agent est déjà servi dans le processus de la session sous le même nom de session.

Un agent servi ainsi écrit son journal dans `acp-debug.log`, comme un processus agent, et ne demande jamais rien au
terminal : une valeur `{{INPUT:KEY}}` manquante fait échouer l’exécution en nommant la clé. Deux choses diffèrent d’un processus enfant.
Un serveur MCP démarré par l’agent continue de tourner jusqu’à la fin du processus de la session, une exécution ultérieure le réutilise donc. Et les versions
publiées s’arrêtent net en cas de panic : un panic dans l’agent met donc aussi fin au processus de la session.

Pour les exécutions d’agents de tap, `tap(action="send", session="RUN_ID", prompt="...")` met en file un autre `session/prompt` ordinaire
sur la connexion enfant existante. Les prompts s’exécutent l’un après l’autre dans la même session enfant. Le parent garde l’entrée ouverte
tant qu’un prompt ou du travail en arrière-plan est actif, puis vide les prompts acceptés avant de fermer l’entrée et de renvoyer la
réponse combinée. Le résultat de `send` confirme la mise en file, pas l’achèvement.

## Moniteur de boîte de réception en arrière-plan

Les sessions ACP lancent automatiquement une tâche de fond qui surveille les planifications et la boîte de réception de la session pour les
messages mis en file en interne, comme le travail planifié, les agents en arrière-plan, les exécutions de tap, les compétences, les moniteurs, les jobs détachés et les retours des garde-fous.
ACP ne démarre pas les écouteurs `octomind send` ni de webhooks utilisés par `octomind run`. Quand un message arrive :

1. Le moniteur acquiert la session (par un verrou d’exclusion propre à la session, il n’entre donc jamais en course avec un prompt utilisateur simultané).
2. Il présente au client le message injecté comme un `UserMessageChunk` préfixé de son étiquette de source, par exemple `[schedule
  abc12345] run the test suite`.

3. Il traite le message par tout le pipeline d’IA (appels d’outils, diffusion, etc.).
4. Il diffuse la réponse au client ACP.
5. Il rend la session au pool.

La voie du prompt présente aussi le travail en file dans la boîte de réception comme des fragments utilisateur étiquetés par source avant le nouveau prompt utilisateur.

Le moniteur ne fait pas de sondage. Il met en file les entrées de planification échues ou sur inactivité, puis attend le prochain minuteur de planification ou
un nouveau message dans la boîte de réception. Il quitte quand la session est détruite.

## Élicitation MCP

Quand un serveur MCP demande une saisie à l’utilisateur en plein appel d’outil, Octomind la transmet au client en requête ACP
`elicitation/create`, limitée à la session et à l’appel d’outil qui l’a déclenchée. Le client doit pour cela
annoncer `clientCapabilities.elicitation` dans `initialize` : avec la capacité `form`, les demandes de formulaire sont transmises ;
les demandes par URL exigent aussi la capacité `url`. Sans la capacité, l’élicitation est déclinée. La réponse
`accept` (avec contenu), `decline` ou `cancel` du client repart inchangée au serveur MCP.

## Commandes d’extension

Au-delà des commandes slash envoyées comme prompts, un hôte peut invoquer les commandes de session par programme avec la méthode
d’extension ACP `octomind/command`.

> Le `_` initial fait partie du nom de méthode sur le réseau. L’agent reconnaît `_octomind/command`.

Sur le fil, incluez le tiret bas initial et une barre oblique initiale dans la commande (contrairement aux commandes WebSocket) :

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**Requête** (`CommandRequest`) :

| Champ | Type | Notes |
|-------|------|-------|
| `session_id` | string | Session dans laquelle exécuter la commande |
| `command` | string | Commande à exécuter, par exemple `/info` |
| `args` | string[] | Arguments optionnels (défaut `[]`) |

**Réponse** (`CommandResponse`) :

| Champ | Type | Notes |
|-------|------|-------|
| `success` | bool | La commande s’est-elle exécutée avec succès |
| `output` | JSON \| null | Sortie structurée de la commande, s’il y en a |
| `error` | string \| null | Message d’erreur quand `success` est false |

Par exemple, une commande traitée peut renvoyer :

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

Le résultat de la commande se traduit ainsi dans la réponse :

| Résultat de la commande | Réponse |
|----------------|----------|
| Traitée | `success: true`, `output: null`, `error: null` |
| Traitée avec sortie | `success: true`, `output` = le JSON de la commande |
| Sortie, ou changement de session tel que `/new` | `success: true`, `output` = `{ "action": "exit" }` |
| Traitée comme saisie utilisateur (commande inconnue) | `success: false`, `error` = `"Unknown command: <command>"` |

`/done` par la méthode d’extension ne fait que compresser : il ignore les `args` qui suivent. Envoyez `/done` dans `session/prompt` quand
vous voulez que les instructions à la suite soient traitées. Les autres commandes de session, comme `/status`, fonctionnent par l’un ou l’autre canal :

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## Annulation

Une notification `session/cancel` demande à la session visée d’arrêter l’opération en cours. Le prompt en attente renvoie alors
`StopReason::Cancelled` au lieu de `StopReason::EndTurn`. L’agent tourne sur un seul thread, l’arrêt ne prend donc effet
que lorsque l’opération en cours attend à nouveau (par exemple le réseau).

Envoyez l’annulation sans ID de requête JSON-RPC pendant qu’un prompt tourne :

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

Les prompts et les commandes d’extension d’une même session attendent sur le même verrou d’exclusion. L’annulation signale l’opération
active ; des échecs d’API peuvent tout de même renvoyer une erreur JSON-RPC au lieu d’un résultat annulé réussi.

## Questions fréquentes

| Symptôme | À vérifier |
|---------|---------------|
| La commande apparaît dans l’éditeur mais n’y fait rien | `/clear` et `/copy` agissent sur la machine de l’agent. `/new` ne fait que signaler une demande de sortie. |
| L’hôte attend indéfiniment après `/exit` | `/exit` signale l’intention ; fermez le stdin du sous-processus pour terminer ACP. |
| Le webhook ne reçoit aucune requête | ACP n’a pas d’option `--hook` et ne démarre aucun écouteur HTTP ; utilisez le démon run. |
| Méthode d’extension introuvable | Envoyez `_octomind/command` sur le fil et `/info` ou une autre commande préfixée d’une barre. |
| Ni utilisation ni données de vérification | Préservez `params._meta` sur les notifications et `result._meta` sur les résultats. |
| Pas de réponse au démarrage | Examinez les trois fichiers journaux ci-dessus et le stderr de démarrage capturé. |

## Capacités de l’agent

La réponse à `initialize` annonce :

- **Version du protocole** : `ProtocolVersion::LATEST` (la version la plus récente gérée par la crate `agent_client_protocol`
  embarquée).

- **Identité de l’agent** : `agentInfo` = `{ name: "octomind", version: <crate version> }`.
- **Gestion des sessions** : `loadSession: true` ; `session/new` et `session/load` (reprise par id de session) sont
  tous deux pris en charge.

- **Prompt** : `image: true` (images en base64 en ligne) et `embeddedContext: true` (ressources textuelles intégrées et vidéo ;
  voir [Contenu du prompt](#contenu-du-prompt)).

- **MCP** : `http: true` : le transport HTTP est annoncé pour que les clients proposent des serveurs MCP HTTP. SSE n’est **pas** géré et
  ces serveurs sont ignorés en silence.

- **Annulation** : les prompts en cours peuvent être annulés.
- **Commandes d’extension** : `_meta["octomind.dev"] = { commands: true }` signale la prise en charge de la méthode d’extension
  `octomind/command` (voir [Commandes d’extension](#commandes-dextension)).

## Commandes slash annoncées

Après la création d’une session, l’agent envoie un `AvailableCommandsUpdate` listant les commandes slash que le client peut proposer.
Les noms sont envoyés **sans** le `/` initial (le client l’ajoute à l’affichage). C’est l’ensemble annoncé par ACP, distinct
de l’ensemble complet des commandes de la CLI interactive :

| Commande | Indice de saisie | Description |
|---------|-----------|-------------|
| `help` | — | Afficher les commandes disponibles |
| `role` | `<role_name>` | Voir ou changer le rôle courant |
| `model` | `<provider:model>` | Voir ou changer le modèle d’IA courant |
| `done` | — | Forcer la compression du contexte de conversation ; avec un plugin qui apprend des sessions, démarrer aussi l’extraction de leçons en arrière-plan |
| `info` | — | Afficher la ventilation des tokens et des coûts de cette session |
| `clear` | — | Effacer l’écran |
| `copy` | `[last\|assistant\|user\|all]` | Copier la dernière réponse dans le presse-papiers |
| `context` | `[all\|assistant\|user\|tool\|large]` | Afficher le contexte de session |
| `list` | `[page]` | Lister toutes les sessions disponibles |
| `new` | `[title]` | Signale seulement une demande de sortie ; créez les sessions avec `session/new` |
| `rename` | `[title]` | Définir le titre affiché de la session (sans titre, il est effacé) |
| `reply` | `[N\|words]` | Renvoyer une réponse antérieure sous forme de texte cité |
| `run` | `<command_name>` | Exécuter une couche de commande |
| `workflow` | `<workflow_name> [input]` | Lister les workflows des taps ou en lancer un |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | Gestion des serveurs MCP |
| `plan` | — | Afficher le plan courant |
| `prompt` | `[template_name]` | Gérer les gabarits de prompts |
| `image` | `<path>` | Joindre une image au message suivant |
| `video` | `<path>` | Joindre une vidéo au message suivant |
| `loglevel` | `[none\|info\|debug]` | Régler le niveau de journalisation |
| `report` | `[day\|week\|month] [here]` | Générer un rapport d’utilisation détaillé de cette session ; `day`, `week` et `month` couvrent les sessions CLI interactives par jour et projet, `here` seulement le projet courant |
| `skill` | `[name\|pattern\|page]` | Lister, filtrer ou activer/désactiver des compétences |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | Voir ou changer le niveau d’effort de raisonnement |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | Planifier un message à injecter plus tard |
| `status` | `[agents\|monitors\|jobs]` | Afficher les agents actifs, les jobs MCP et les moniteurs de commandes |
| `share` | — | Téléverser la session et afficher une URL de partage |
| `analyze` | — | Afficher l’URL d’une visionneuse web pour la session ; elle ne fonctionne que sur la machine de l’agent |
| `usage` | — | Afficher les dépenses et quotas du compte Octomind connecté |
| `login` | — | Démarrer la connexion au compte Octomind |
| `exit` | — | Signaler une demande de sortie ; l’arrêt du sous-processus reste à la charge de l’hôte |

Les commandes slash sont envoyées en texte `session/prompt` ordinaire, selon la spécification ACP. L’agent intercepte tout prompt commençant
par `/` *avant* le pipeline d’IA, l’exécute par le gestionnaire de commandes de session et renvoie le résultat en
`agent_message_chunk`. `/done` (éventuellement avec des instructions à la suite, par exemple `/done now write tests`) est intercepté
en premier : il compresse la conversation, signale un fragment de statut et, si des instructions suivent, les traite
ensuite comme un prompt normal.

Par exemple, demandez des informations MCP par le canal du prompt :

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

Utilisez la référence des [commandes de session](../reference/02-session-commands.fr.md) pour des exemples d’arguments. Les plugins peuvent ajouter leurs
propres commandes à la liste. `/done` compresse la conversation, et un plugin qui apprend des sessions démarre aussi l’extraction
de leçons. `clear` et `copy` s’exécutent sur la machine de l’agent : ils n’effacent pas votre éditeur et ne copient pas dans son presse-papiers.
`/reply` renvoie la réponse citée en texte JSON ; elle ne peut pas remplir la saisie de l’éditeur.

## Contexte de session transmis aux serveurs MCP en aval

Ceci ne fait **pas** partie de la négociation ACP avec l’hôte. Ce sont des informations client qu’Octomind envoie en aval aux serveurs
MCP. Les requêtes MCP modernes les portent à chaque requête (chaque appel d’outil nomme sa propre session, même sur une connexion
partagée) ; le repli ancien les porte dans `initialize`. Dans les deux cas, `capabilities.experimental.session` a
cette forme :

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` est le `octolib::utils::path_to_id` haché de `workdir`, `workdir` est le répertoire d’ancrage de la session,
`git` indique si `workdir` est lui-même une racine de dépôt git, `shell` indique si la session peut appeler l’outil `shell` de
ce serveur, et `context_epoch` (requêtes modernes seulement) change
chaque fois que le modèle perd des résultats d’outils qui lui avaient été servis. Le détail des champs et les règles que suivent les serveurs sont dans
[Développement de serveurs MCP](../dev/03-mcp-server-development.fr.md#contexte-de-session-pour-les-serveurs-externes).

## Voir aussi

- [Implémentation ACP](../../src/acp/agent.rs), [distribution des extensions](../../src/acp/commands.rs) et [options de la
  CLI](../../src/commands/acp.rs).

- [Gestionnaires de commandes partagés](../../src/session/chat/session/commands/mod.rs) et [client de sous-processus
  ACP](../../src/acp/driver.rs).

- [Serveur WebSocket](01-websocket-server.fr.md) : transport par trames JSON et formes d’événements partagées.
- [Mode démon et hooks de webhooks](03-daemon-and-hooks.fr.md) : injection externe avec `run`.
- [Intégration dans les éditeurs](../usage/12-editor-integration.fr.md) : mise en place des éditeurs.
- [Commandes de session](../reference/02-session-commands.fr.md) : arguments et exemples des commandes.
