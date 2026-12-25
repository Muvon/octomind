# Intégration à un tableau de bord web : embarquer un agent IA par WebSocket

Utilisez ce guide pour relier un tableau de bord dans le navigateur au serveur WebSocket d’Octomind et embarquer un agent IA dans votre frontend web.
Il couvre la mise en place d’une session, l’achèvement d’une requête, les références de médias et les limites de déploiement pour les développeurs frontend.

## Démarrer le serveur

Lancez-le depuis le checkout sur lequel l’assistant doit travailler, avec les identifiants du fournisseur configurés.

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` vaut `127.0.0.1` par défaut et `--port` (abrégé `-p`) vaut `8080`, un simple `octomind server` écoute donc sur
`ws://127.0.0.1:8080`. L’argument positionnel optionnel `TAG` sélectionne un agent de tap comme `assistant` ou
`developer` ; omettez-le pour utiliser le `default` racine. Un nom simple ne se résout que s’il est explicitement défini sous
`[[roles]]` en local ; les rôles locaux inconnus et les agents de tap absents font échouer la résolution ou l’initialisation de la session.

```bash
octomind server -p 8080
```

Comme le tableau de bord se connecte depuis un navigateur, vous devez mettre l’origine de la page sur liste d’autorisation : le serveur refuse toute négociation
portant un en-tête `Origin` non listé :

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

Passez `--allow-origin` une fois par origine. Voir [Origines de navigateur](../integration/01-websocket-server.fr.md#origines-de-navigateur) pour
comprendre pourquoi ce n’est pas facultatif.

Pour un proxy de production sur la même machine servant `https://ai.yourcompany.com`, gardez le backend en loopback :

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> Le serveur applique la liste d’autorisation exacte des origines de navigateur, mais il ne fournit ni authentification d’utilisateur, ni autorisation, ni
> TLS. Tout client autorisé capable d’atteindre le socket peut piloter des sessions avec les identifiants partagés du processus. Placez
> les déploiements non locaux derrière un proxy inverse qui fournit TLS et l’authentification.

## Configurer un proxy de production

Cet exemple nginx suppose que votre certificat, votre fichier de mots de passe et la construction du frontend existent déjà aux chemins indiqués. Remplacez
le domaine et les chemins par les valeurs de votre déploiement. Servez la page depuis la même origine que celle autorisée ci-dessus ; le navigateur
se connecte à `wss://ai.yourcompany.com/ws`.

```nginx
# /etc/nginx/sites-available/octomind
server {
    listen 443 ssl;
    server_name ai.yourcompany.com;

    ssl_certificate /etc/letsencrypt/live/ai.yourcompany.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/ai.yourcompany.com/privkey.pem;

    auth_basic "Octomind";
    auth_basic_user_file /etc/nginx/octomind.htpasswd;

    # WebSocket proxy
    location /ws {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # Static frontend
    location / {
        root /var/www/dashboard;
        try_files $uri /index.html;
    }
}
```

## Se connecter depuis JavaScript

Lancez ceci dans une page servie depuis l’origine autorisée. Chaque appel crée une session neuve sauf si vous passez un nom enregistré. Il
traite une requête de premier plan par connexion ; gardez un consommateur d’événements de longue durée pour les sessions qui planifient ou délèguent
du travail en arrière-plan. Fermer un socket n’est pas une demande d’annulation au sens du protocole.

```javascript
function askOctomind(url, question, requestedSession) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let activeSession = '';
    let promptSent = false;
    let settled = false;
    const parts = [];
    const timer = setTimeout(() => finish(new Error('Timed out waiting for the server')), 600000);

    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      ws.close();
      if (error) reject(error);
      else resolve({ sessionId: activeSession, answer: parts.join('\n') });
    }

    ws.onopen = () => ws.send(JSON.stringify({
      type: 'session', request_id: 'session-1', session_id: requestedSession,
    }));

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'error') {
          finish(new Error(msg.message));
          return;
        }
        // The welcome has no session_id; ack is receipt, not completed setup.
        if (msg.type === 'status' && msg.session_id && !msg.data && !promptSent) {
          activeSession = msg.session_id;
          promptSent = true;
          ws.send(JSON.stringify({
            type: 'message', request_id: 'question-1',
            session_id: activeSession, content: question,
          }));
        } else if (msg.session_id === activeSession) {
          if (msg.type === 'assistant') parts.push(msg.content);
          if (msg.type === 'tool_use') console.log('tool:', msg.tool, msg.params);
          if (msg.type === 'injected') console.log('inbox:', msg.source_label, msg.content);
          if (msg.type === 'cost' && promptSent) finish();
        }
      } catch (error) {
        finish(error);
      }
    };
    ws.onerror = () => finish(new Error('WebSocket connection failed'));
    ws.onclose = () => finish(new Error('Connection closed before completion'));
  });
}

askOctomind('ws://127.0.0.1:8080', 'Explain how authentication works')
  .then(console.log)
  .catch(console.error);
```

## Exécuter des commandes de session

Sur une connexion établie, envoyez un nom de commande nu, sans `/`. Pour une session établie comme `dev-session` :

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

Attendez un `status` portant `data` pour l’achèvement d’une commande comme `info` ; en général les commandes n’émettent pas `cost`. Un
tour de message se termine par `cost`, après un `error` s’il a échoué ; un message refusé avant son tour ne reçoit qu’`error`.
`request_id` figure sur les accusés, certaines erreurs et la trame `cost` qui termine votre tour, pas sur les événements `assistant` ni sur les
`status` de commande. Suivez une seule opération en cours par connexion et ne supposez pas que toute erreur a un ID de
corrélation.

## Envoyer des références de médias

Un accusé de `session` annonce `message_attachments_v1`. Envoyez le média par votre propre backend avant d’envoyer
un seul `message` atomique contenant le texte et les références de pièces jointes ; ce serveur n’a pas de point d’envoi de fichiers. La racine des médias est
`OCTOMIND_MEDIA_ROOT` (défaut `/home/octo/.octomind/media`), indépendante de `OCTOMIND_DATA_DIR`.

Pour tester avec une image locale, utilisez un `screenshot.png` existant (5 MiB au plus). Arrêtez le serveur précédent et redémarrez-le avec
la même racine de médias :

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

Après avoir établi `dev-session`, envoyez cette trame, en remplaçant `size` par le nombre d’octets du fichier :

```json
{
  "type": "message",
  "request_id": "image-1",
  "session_id": "dev-session",
  "content": "Explain this screenshot.",
  "attachments": [{
    "id": "ABCDEFGHIJKLMNOPQRSTUVWX",
    "kind": "image",
    "media_type": "image/png",
    "name": "screenshot.png",
    "size": 1024
  }]
}
```

L’ID doit faire exactement 24 lettres ou chiffres ASCII et correspondre à exactement un fichier ordinaire, sans lien symbolique, nommé `ID.extension`. Le
modèle doit gérer la vision pour les images ou la vidéo pour les vidéos. La lisibilité des références audio est vérifiée mais elles ne sont pas
transmises au modèle. Voir le [contrat des pièces jointes](../integration/01-websocket-server.fr.md#du-client-au-serveur) pour tous les
détails de la charge.

## Faire tourner plusieurs sessions

Utilisez des connexions séparées pour le travail de premier plan simultané, car une connexion traite une requête à la fois. La
fonction ci-dessus ouvre une connexion par appel et omet le nom de session pour obtenir des sessions distinctes :

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

D’une connexion à l’autre, un message ou une commande qui trouve sa session verrouillée renvoie une erreur d’occupation. Attendez l’achèvement avant
une autre opération sur la même session. Se déconnecter ne supprime pas l’historique ; passez un `sessionId` renvoyé en
troisième argument de la fonction pour reprendre. Les ID de session ne sont pas des limites d’autorisation entre utilisateurs : tous les clients partagent les identifiants,
l’accès au système de fichiers et les outils configurés du processus serveur.

## Questions fréquentes

- **Pourquoi la négociation du navigateur renvoie-t-elle 403 ?** Autorisez l’origine exacte de la page, schéma et port compris. Les clients
  natifs sans en-tête `Origin` contournent ce contrôle ; une liste d’autorisation ne les authentifie pas.
- **Pourquoi un accusé est-il arrivé avant un échec ?** Un accusé signifie qu’une entrée analysée et validée a été reçue, pas que sa session
  existe, qu’elle a obtenu un verrou ou que l’exécution a réussi. Un JSON invalide ou des erreurs de validation sémantique ne reçoivent pas d’accusé.
- **Pourquoi une réponse est-elle incomplète ?** Traitez `error`, la fermeture anticipée du socket et un délai côté client. Un événement `assistant`
  contient un bloc de la réponse, pas forcément un token. Continuez à lire les événements pour les sessions qui exécutent du travail en arrière-plan.
- **Pourquoi une grosse charge a-t-elle coupé la connexion ?** Les limites de trame et de message, comme la validation du contenu, sont de 10 MiB. L’enveloppe
  sérialisée compte dans la limite de transport ; des trames trop grandes peuvent fermer la connexion sans erreur applicative.

## Messages du protocole

| Sens | Type | Rôle |
|-----------|------|---------|
| Client -> Serveur | `session` | Créer ou reprendre une session (sans appel à l’IA). Sans `session_id`, le serveur crée une session nommée automatiquement ; avec un `session_id`, il reprend cette session si elle existe sur le disque, sinon il en crée une de ce nom. Le `resume` optionnel (`stream`, `after`) rejoue la sortie manquée par une connexion coupée et reprend la sortie de la session. |
| Client -> Serveur | `message` | Envoyer une saisie utilisateur (champ `content`, 10 MiB au plus ; `attachments` optionnel) |
| Client -> Serveur | `command` | Exécuter une commande de session (champ `command`, nom nu sans le `/` initial ; tableau `args` optionnel) |
| Serveur -> Client | `ack` | Accusé de réception quand une entrée client analysée et validée est lue (`message_type`, `request_id` optionnel, `session_id` optionnel, `status = "received"` ; les accusés de session annoncent aussi `capabilities` et, une fois liée, le `stream` et son `stream_seq`, plus `resumed` quand une reprise a été demandée). Une entrée mal formée ou invalide renvoie `error` à la place. |
| Serveur -> Client | `assistant` | Texte de réponse de l’IA (`content`) |
| Serveur -> Client | `thinking` | Réflexion étendue (`content`, si le modèle la gère) |
| Serveur -> Client | `tool_use` | Outil en cours d’appel (`tool`, `tool_id`, `server`, `params`) |
| Serveur -> Client | `tool_result` | Résultat d’exécution d’un outil (`tool`, `tool_id`, `server`, `content`, `success`) |
| Serveur -> Client | `cost` | Utilisation et coût cumulés de la session ; termine un tour de message (même échoué ou annulé) et chaque tour que la session démarre d’elle-même |
| Serveur -> Client | `status` | Texte de statut libre dans `message` (par exemple l’accueil de connexion, `Session created: <id>` / `Session resumed: <id>`, les avis de commande exécutée, `Session ended`, `Conversation compressed`). Les statuts d’achèvement de commande portent `data` ; les tours de message se terminent par `cost`. Peut porter un `session_id` optionnel. |
| Serveur -> Client | `error` | Texte d’erreur dans `message`, avec `request_id` sur certains chemins d’échec ; il n’est pas garanti |
| Serveur -> Client | `mcp_notification` | Notification relayée d’un serveur MCP (`server`, `method`, `params`, `tool_id` optionnel) |
| Serveur -> Client | `skill` | Événement de cycle de vie d’une compétence (`action` = activate/use/forget, `name`, `trigger` optionnel) |
| Serveur -> Client | `evolution` | Événement de cycle de vie d’un comportement fondé (`action`, `id`, `name`, `kind`, `state`, `scope`) ; défini, mais pas envoyé actuellement |
| Serveur -> Client | `injected` | Entrée de la boîte de réception ajoutée à la conversation (`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`) ; émise juste avant la réponse de l’IA pour que l’interface puisse montrer ce qui l’a déclenchée |

Chaque trame produite par une session porte aussi `stream_seq` (1, 2, 3 … par flux), un tableau de bord qui se reconnecte peut donc
se rattacher avec `resume` et n’afficher que ce qu’il a manqué.

Pour la liste exhaustive des champs, voir la [référence WebSocket](../integration/01-websocket-server.fr.md).

## Voir aussi

- [Référence du serveur WebSocket](../integration/01-websocket-server.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Webhooks pilotés par événements](02-event-driven-agent.fr.md)
