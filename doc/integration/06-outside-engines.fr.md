# Moteurs externes : un seul client pour Claude Code, Codex et d’autres

Un seul client permet à votre application ou bot de parler à six programmes de développement, de Claude Code et Codex à Octomind, avec le même JSON. `octomind server` exécute une session sur Octomind ou sur Claude Code, Codex, Antigravity, OpenCode ou Pi, et votre client n’a pas à connaître les différences.

Un **moteur** est le programme qui réfléchit et fait le travail dans une session. Un **moteur externe** est l’un des cinq qui ne sont pas Octomind. Cette page s’adresse à ceux qui construisent un client. Les messages eux-mêmes se trouvent dans [Serveur WebSocket](01-websocket-server.fr.md#moteurs-externes) ; pour ajouter un autre programme, lisez [Ajouter un moteur](../dev/06-adding-an-engine.fr.md).

## Ce que reçoit votre client

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

Avec chaque moteur, votre client peut :

- envoyer un message et lire la réponse au fur et à mesure qu’elle s’écrit (`assistant`), ce que pense le programme (`thinking`), et chaque commande, modification de fichier ou appel d’outil avec son résultat (`tool_use`, `tool_result`) ;
- arrêter un tour (`cancel`). Un **tour** est tout ce qui se trouve entre un message et la trame `cost` qui le termine ;
- montrer une question du programme à la personne et renvoyer la réponse (`elicitation`, `elicitation_response`) ;
- envoyer des images avec un message (`attachments`) ;
- reprendre la conversation plus tard, même après un redémarrage du serveur, avec le même `session_id` ;
- lire ou changer le modèle et l’effort de raisonnement (`command` avec `model` ou `effort`) ;
- donner au programme vos propres outils (voir [Vos propres outils et instructions](#vos-propres-outils-et-instructions)).

Le programme est celui de son éditeur, sans modification. Il utilise ses propres modèles, ses propres outils et ses propres fichiers. Octomind le démarre, transmet les messages et traduit ce qu’il dit.

## Installation

Installez les programmes voulus sur la machine qui exécute `octomind server`, pour le même utilisateur. Le serveur les trouve dans son `PATH` et cherche à nouveau à chaque connexion : un programme fraîchement installé ne demande aucun redémarrage.

| Moteur | Installation | Version avec laquelle nos tests ont été enregistrés |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), sous le nom `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, avec `pi-acp` 0.0.36 |

`codex-acp` et `pi-acp` sont des adaptateurs : de petits programmes qui donnent à Codex et à Pi un protocole qu’un autre programme peut parler. `codex-acp` apporte sa propre copie de Codex. Installez aussi `@openai/codex` si vous voulez la commande `codex` pour vous connecter. Pi ne fonctionne pas comme moteur sous Windows.

## Connexion et paiement

La personne qui utilise le programme paie son éditeur, par un abonnement ou par une clé d’API. Octomind n’ajoute rien à cette facture et ne peut pas la voir : `session_cost` vaut toujours `0`.

Connectez-vous une fois dans un terminal sur cette machine, avec l’utilisateur qui exécute le serveur. Toutes les sessions du serveur utilisent ensuite cette connexion. Ou mettez une clé dans l’environnement d’`octomind server` et redémarrez-le.

| Moteur | Connexion dans un terminal | Clé dans l’environnement |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` ou `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | la variable du fournisseur de modèles que vous utilisez |
| `pi` | `pi auth login <provider>` | la variable du fournisseur de modèles que vous utilisez |

Une clé pour Codex est transmise à chaque démarrage, et Codex l’enregistre dans son fichier de connexion. Quand la variable disparaît, Octomind déconnecte à nouveau Codex, mais laisse en place une connexion faite par la personne.

Les éditeurs ont des règles pour les produits construits sur leurs programmes. Lisez-les avant de livrer. Au 25 décembre 2026 :

- Anthropic demande que chaque utilisateur final se connecte avec sa propre clé ou son propre abonnement, et que vous ne payiez ni ne revendiez l’usage de Claude en son nom ([page juridique de Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI indique que la connexion par le serveur d’application Codex, que `codex-acp` exécute, n’a jamais été permise pour les services commerciaux ou hébergés ([Codex app server](https://learn.chatgpt.com/docs/app-server)).
- Google permet d’exécuter Antigravity non modifié par ses interfaces prises en charge, et interdit de partager l’accès d’une personne entre plusieurs utilisateurs ([conditions d’Antigravity](https://antigravity.google/terms)).

## Un client complet

Ce client demande Node.js 22 ou plus récent et aucun paquet. Il liste les moteurs installés, ouvre une session sur celui que vous nommez, envoie un message, affiche le texte et les étapes, vous pose les questions du programme et arrête le tour avec Ctrl+C.

Enregistrez-le sous `engine-client.mjs` :

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

Démarrez le serveur, puis le client dans le dossier où le programme doit travailler :

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

La première commande affiche les moteurs installés :

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

Un tour avec une seule étape ressemble à ceci. Le texte vient d’un test avec une doublure du modèle :

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

Quatre points de ce client sont faciles à rater :

- **La liste des moteurs vient d’`observe`**. La trame `observing` liste `engine_<id>_v1` pour chaque moteur installé. La réponse à une trame `session` les liste aussi, mais cette trame crée une session.
- **C’est la trame `cost` qui termine un tour, pas le dernier texte**. Un tour en échec envoie d’abord `error` puis `cost`. Seule une requête refusée avant le début de son tour n’a pas de `cost`. Son `error` n’a pas de `stream_seq`.
- **Une question peut survivre à son tour**. Codex peut continuer sans la réponse et terminer le tour. Une réponse envoyée plus tard démarre un autre tour, qui s’ouvre par une trame `injected` et se termine par une trame `cost` sans `request_id`.
- **`thinking` remplace, `assistant` ajoute**. Chaque trame `thinking` d’un moteur externe contient la pensée en cours jusque-là, réduite à ses 2 derniers Ko. Ce client laisse les pensées de côté.

Le client refuse les questions sans formulaire, comme une demande d’ouvrir une page web. Il se termine aussi quand la connexion tombe. Une application doit se reconnecter et envoyer `resume` ; voir [Position dans le flux et reprise](01-websocket-server.fr.md#position-dans-le-flux-et-reprise).

Si le serveur a un token (`OCTOMIND_SERVER_TOKEN`), transmettez-le à la connexion. Ce second argument fonctionne dans Node.js ; les navigateurs ne l’ont pas :

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Vos propres outils et instructions

Nommez un [rôle](../usage/06-roles.fr.md) dans le champ `role` de la trame `session`. Le programme en reçoit deux choses : le texte `system` du rôle, ajouté aux instructions propres au programme, et les outils des serveurs MCP du rôle. **MCP** est le Model Context Protocol, une façon commune de proposer des outils à un modèle.

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

Octomind effectue lui-même les appels et ne transmet pas au programme les réglages de vos serveurs MCP. Dans `tool_use`, un tel appel porte le nom de l’outil et le nom de votre serveur dans `server`. Un appel aux outils propres au programme y porte l’id du moteur. Les outils intégrés d’Octomind ne sont pas proposés aux moteurs externes.

## Différences entre les moteurs

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Noms dans `tool` | les siens, comme `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | les siens, comme `bash` | les siens, comme `bash` |
| Questions à la personne | le tour attend | peut survivre au tour | le tour attend | aucune vue dans nos tests | aucune vue dans nos tests |
| Tours qu’il lance de lui-même | après un travail en arrière-plan | après une réponse tardive | après la fin d’un serveur laissé en marche | non signalés | non signalés |
| Nombre de tokens dans `cost` | oui | oui | oui | oui | toujours 0 dans nos tests |
| Appel le plus long d’un de vos outils | aucune limite fixée | 15 minutes | 3 minutes | 15 minutes | 15 minutes |
| Mémoire après un tour court | 140 à 145 Mo | 250 à 300 Mo | environ 270 Mo | 420 à 620 Mo | 116 à 132 Mo |

- Codex et Antigravity décrivent les étapes à leur manière, Octomind donne donc des noms courts aux plus courantes. Les étapes non listées gardent le nom du programme.
- Avec Claude Code, `cost` porte `"pending_work": true` tant qu’un sous-agent travaille encore. Un autre tour suivra.
- Pour vos outils, le `timeout_seconds` du serveur MCP s’applique aussi. Seul un réglage de la personne peut relever les 3 minutes d’Antigravity.
- `/model` et `/effort` acceptent ce que propose le programme et refusent le reste en le nommant. Les niveaux d’effort existants dépendent du modèle.
- Nous avons mesuré la mémoire le 25 décembre 2026 sous Linux.

## Erreurs

| Erreur | Ce que votre application doit faire |
|-------|-------------------------|
| `engine_unavailable` | Rien n’a été créé. Dites quel programme manque, ou proposez un autre moteur. |
| `engine_sign_in` | Demandez à la personne de se connecter sur cette machine, puis renvoyez le message. Le message suivant redémarre le programme, qui lit la nouvelle connexion. Une clé modifiée demande un redémarrage du serveur. |
| `engine_limit` | Affichez le message et ne réessayez pas de vous-même : le compte de la personne est épuisé. |
| `engine_session_lost` | Démarrez une nouvelle session avec un nouveau `session_id`. Le programme a supprimé la conversation, et tout autre message ici échouera de la même façon. |
| `engine_failed` | Affichez le message, qui reprend les mots du programme. La session reste utilisable. |
| `elicitation_gone` | Fermez le formulaire : plus personne n’attend cette réponse. |
| aucun `code`, "is busy processing another request" | Attendez et renvoyez. Cela arrive aussi pendant quelques secondes après un arrêt, le temps de terminer un programme qui n’a pas réagi. |

Les erreurs sans `code` peuvent aussi porter sur la requête, par exemple une pièce jointe manquante.

## Limites

- **Accès complet**. Le programme exécute des commandes et modifie des fichiers sans demander, avec les droits de l’utilisateur du serveur. Il reçoit aussi l’environnement du serveur, sauf `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` et `OCTOMIND_SERVER_TOKEN`. Toute personne qui peut se connecter peut l’utiliser. Définissez `OCTOMIND_SERVER_TOKEN`, et lancez un serveur par personne, dans un conteneur si la machine contient autre chose. Voir [Une seule identité par processus](01-websocket-server.fr.md#une-seule-identité-par-processus).
- **Un moteur et un dossier par session**. Les deux sont fixés à la création de la session. Envoyez le même `engine` dans chaque trame `session`. Pour changer l’un ou l’autre, démarrez une nouvelle session.
- **Pas de vidéos**. Les images fonctionnent avec tous les moteurs ; un message avec une vidéo est refusé.
- **Programmes en marche**. Chaque conversation ouverte a son propre programme. Octomind leur accorde la moitié de la mémoire de la machine et compte 640 Mio pour chacun, une machine de 4 Gio en exécute donc trois. Là où il ne peut pas lire la mémoire (macOS et Windows), la limite est de quatre. Il arrête alors celui qui est inactif depuis le plus longtemps ; sa conversation continue au message suivant. Les programmes au travail ne sont jamais arrêtés pour cela, même au-delà de la limite.
- **Démarrage**. Un programme qui n’est pas prêt après 120 secondes fait échouer le tour avec `engine_failed`.
- **Étapes longues**. Un texte de plus de 64 Kio dans une étape garde son début et sa fin, avec une note sur la quantité omise.
- **Fonctions d’Octomind sans effet**. La compression, les plugins, les skills, les planifications et les limites de dépense appartiennent au moteur d’Octomind. Un moteur externe utilise ce qu’il a lui-même.

## Voir aussi

- [Serveur WebSocket](01-websocket-server.fr.md) : tous les messages, le token, la reprise et l’observation.
- [Ajouter un moteur](../dev/06-adding-an-engine.fr.md) : comment connecter un autre programme.
- [Protocole ACP](02-acp-protocol.fr.md) : le sens inverse, où un éditeur ou un autre agent exécute Octomind.
- [Rôles](../usage/06-roles.fr.md) et [Outils MCP](../usage/07-mcp-tools.fr.md) : instructions et outils pour une session.
