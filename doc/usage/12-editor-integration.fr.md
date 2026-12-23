# Intégration dans les éditeurs : Neovim, Zed et JetBrains par ACP

Utilisez ce guide pour relier à Octomind, comme agent de code, un éditeur ou un client compatible ACP tel que Neovim, Zed ou JetBrains.
Il couvre la commande de lancement, la mise en place d’une session, l’injection MCP, le contenu de prompt pris en charge et le dépannage.

## Pour commencer

| Éditeur | Comment il lance les agents ACP | Section |
|--------|----------------------------|---------|
| Neovim | Sous-processus configuré par un plugin | [Neovim](#neovim) |
| Zed | Agent ACP externe natif | [Zed](#zed) |
| IDE JetBrains | Agent ACP externe d’AI Assistant | [IDE JetBrains](#ide-jetbrains) |

Octomind tourne comme agent ACP par stdio en JSON-RPC :

```bash
octomind acp assistant
```

Configurez votre client avec l’exécutable `octomind` et les arguments `acp`, `assistant`. L’éditeur le lance comme
sous-processus et communique en JSON-RPC sur stdio. Le traçage ACP normal va dans des fichiers du sous-répertoire `logs/` du répertoire de
données. Réservez stdout au JSON-RPC ; vérifiez le code de sortie du processus et stderr pour les échecs survenant avant l’initialisation de la
journalisation ACP.

Le rôle ou tag positionnel est optionnel. Omis, l’agent utilise le rôle par défaut de votre configuration (la valeur livrée
est `assistant`). `TAG` peut être :

- un **nom de rôle local** de votre configuration, ou
- un **agent de tap** désigné par son tag : `<namespace>` pour l’agent de base d’un espace de noms (par exemple `developer`), ou `<namespace>:<variant>` pour une variante d’un tap privé (par exemple `acme:reviewer`).

Un rôle local du même nom qu’un agent de tap a priorité. `<namespace>:default` est l’agent de base `<namespace>`.

Pour un rôle de tap, lancez :

```bash
octomind acp developer
```

Omettre le tag utilise le `default` de la configuration, qui est `assistant`. Les noms
d’agents de tap doivent se résoudre à partir de manifestes installés ou récupérés. Le tap intégré par défaut est `muvon/tap`.

Chaque session ACP lance aussi un moniteur de boîte de réception en arrière-plan. Il traite sans attendre de prompt utilisateur les planifications, moniteurs, exécutions de tap,
jobs détachés, compétences, retours de garde-fous et résultats d’agents en arrière-plan mis en file en interne ; ils arrivent
dans l’éditeur comme des fragments de messages côté utilisateur. ACP ne démarre pas les écouteurs `octomind send` ni de webhooks qui appartiennent à
`octomind run`.

## Configurer la commande de lancement

| Option | Description |
|------|-------------|
| `TAG` | Nom d’agent (par exemple `developer`) ou de rôle local. Omettez-le pour la valeur par défaut de la configuration. |
| `--readonly` | N’offre et n’exécute que les outils dont l’annotation MCP `readOnlyHint` est vraie. Un outil sans indice compte comme modifiant, la session n’a donc pas de shell et ne peut pas déléguer. Le mode est fixé pour la session et restauré à la reprise. Cela restreint les outils que le modèle peut appeler ; les scripts que vous avez configurés vous-même (scripts `validate` de compétences, scripts de garde-fous, hooks) tournent toujours. |
| `--name`, `-n` | Nom de session préféré pour la prochaine requête `new_session` |
| `--resume`, `-r` | Reprendre une session précise par son nom au prochain `new_session` |
| `--resume-recent` | Reprendre la session la plus récente du répertoire de travail courant |
| `--model`, `-m` | Remplacer le nom du modèle des sessions démarrées par cet agent (exécution > rôle > tap > `[model]` principal) |
| `--sandbox` | Appliquer le bac à sable de la plateforme avec le répertoire de travail de lancement ; voir la référence de configuration |

Pour une session nommée ou une cible de reprise, passez les options correspondantes dans la liste d’arguments de votre éditeur :

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

Pour remplacer le modèle ou demander le bac à sable :

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`, `--resume` et `--resume-recent` sont consommés par la première requête `session/new`. Les options de modèle s’appliquent aux
sessions créées ou chargées pendant la vie du processus ACP. Démarrez le processus dans le répertoire du projet ;
`session/new` fournit aussi un répertoire de travail de session.

Les formats de configuration des plugins d’éditeurs ne sont pas implémentés dans ce dépôt. Dans la mise en place d’agent externe de votre client, utilisez
l’exécutable et la liste d’arguments ci-dessus ; les exemples de protocole ci-dessous définissent le côté Octomind de la connexion.

## Neovim

> Les extraits côté éditeur ci-dessous sont indicatifs. La forme des configurations de plugins change avec le temps ; vérifiez dans la documentation actuelle de chaque plugin.

### CodeCompanion.nvim

CodeCompanion ne livre pas d’adaptateur `octomind` intégré, vous configurez donc Octomind comme adaptateur ACP personnalisé. Adaptez à la version de CodeCompanion installée.

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

Pour choisir un autre agent de tap, remplacez `assistant` par son nom, comme
`developer` ; `{ "acp" }` utilise la valeur par défaut de la configuration, `assistant`.

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed gère ACP nativement et configure les agents ACP externes sous `agent_servers` ; une entrée d’agent personnalisé prend
`"type": "custom"` plus `command`, `args` et `env`. Ajoutez à votre `settings.json` de Zed :

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

Remplacez `assistant` par un autre nom d’agent comme `developer`, ou retirez le second argument pour utiliser la valeur configurée par défaut.
Voir la documentation de Zed sur la configuration des agents externes pour le schéma de référence.

## IDE JetBrains

Pris en charge par le plugin AI Assistant. Configurez un agent ACP externe :

1. Ouvrez **Settings > Tools > AI Assistant**
2. Ajoutez un agent externe
3. Définissez la commande : `octomind acp assistant` (remplacez `assistant` par un autre nom d’agent comme `developer`, ou omettez-le pour
   la valeur configurée par défaut)

Voir la documentation des agents externes de JetBrains AI Assistant pour le schéma de référence.

## Créer et reprendre des sessions

Un client ACP initialise la connexion, puis crée une session. Ces requêtes JSON-RPC sont envoyées sur des lignes séparées ;
attendez chaque réponse avant la requête suivante. Remplacez `/absolute/project` par le vrai chemin de votre projet :

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

Utilisez le `sessionId` renvoyé pour les requêtes suivantes ; `session-id-from-new` ci-dessous désigne cette valeur :

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

L’agent annonce la prise en charge de `loadSession`. Un client peut restaurer directement un ID enregistré :

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## Injection de serveurs MCP

Les éditeurs peuvent injecter des serveurs MCP supplémentaires dans la session Octomind par les requêtes ACP `session/new` et `session/load`.
Comportement :

- **Portée par session** : les serveurs injectés sont fusionnés dans un instantané de configuration propre à la session et ajoutés aux
  `server_refs` du rôle pour cette session seulement. Votre configuration de base n’est jamais modifiée.
- **Transports pris en charge** : `stdio` et `HTTP` seulement. L’agent annonce la gestion de MCP par HTTP (`mcp_capabilities.http =
  true`) à l’initialisation, les clients proposent donc des serveurs HTTP.
- **Transports non pris en charge** : `SSE` et tout transport inconnu sont ignorés (journalisés, non connectés).
- **Délai** : les serveurs injectés ont 30 secondes par opération ; la progression d’un outil réinitialise l’échéance d’inactivité, avec un plafond
  absolu de 20 fois cette valeur.
- **Identifiants** : le convertisseur actuel copie la commande et les arguments stdio et le nom et l’URL HTTP, mais ignore les entrées `env` stdio
  d’ACP et les `headers` HTTP. Configurez les identifiants dans la configuration d’Octomind ou l’environnement du processus parent.
- **Collisions de noms** : un serveur existant de la configuration l’emporte ; l’injection ne remplace pas un serveur de même nom. Les filtres d’outils du rôle
  s’appliquent toujours, ajouter seulement une référence de serveur ne garantit donc pas que ses outils soient visibles.

Pour un serveur HTTP local qui écoute déjà sur le port 3000 :

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

Examinez les outils obtenus avec `/mcp full`. Voir [Outils MCP](07-mcp-tools.fr.md) pour des exemples TOML de serveurs authentifiés.

## Joindre fichiers, images et vidéo

ACP accepte des blocs de texte, des ressources textuelles intégrées (fichiers mentionnés avec @), des liens de fichiers locaux, des images en base64 en ligne et
des ressources blob intégrées dont le type MIME commence par `video/`. Toutes les images et vidéos d’un prompt sont jointes.
L’audio et les autres ressources blob ne sont toujours pas pris en charge.

Le texte intégré est inclus sous forme de bloc délimité étiqueté par son URI, dans l’ordre du texte du prompt qui l’entoure :

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

Un lien de ressource n’est lu comme texte UTF-8 que si son chemin résolu est dans le répertoire de travail de la session :

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

Les liens hors de ce répertoire (y compris les sorties du répertoire par lien symbolique), les liens distants, les fichiers absents, les répertoires et l’UTF-8 invalide
produisent une courte note dans le prompt. Octomind ne télécharge pas les liens de ressources distants. Le texte intégré et lié partage le
plafond de tokens par prompt des résultats d’outils, `mcp_response_tokens_threshold` (défaut `20000`). Le texte au-delà est coupé avec
un avis.

Pour un exemple concret d’image, ce prompt JSON-RPC joint un PNG d’un pixel :

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

Pour la vidéo, construisez un bloc de ressource avec les octets en base64 de votre fichier :

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

Remplacez `BASE64_VIDEO_BYTES` par les données vidéo encodées et placez le bloc dans `session/prompt.params.prompt` à côté du
texte. L’URI étiquette la ressource ; le gestionnaire consomme `blob`. Le modèle choisi doit gérer les médias que vous envoyez.

## Commandes slash disponibles

L’agent ACP annonce actuellement **26 noms de commandes** pendant la session. Les noms sont envoyés **sans le `/` initial** :
le client l’ajoute à l’affichage :

`help`, `role`, `model`, `done`, `info`, `clear`, `copy`, `context`, `list`, `session`, `run`, `workflow`, `mcp`,
`plan`, `prompt`, `image`, `video`, `loglevel`, `report`, `skill`, `effort`, `schedule`, `agents`, `usage`, `login`,
`exit`

Remarques :

- Le menu omet certaines commandes enregistrées et inclut aussi deux noms non pris en charge. Des commandes comme
  `/share`, `/analyze`, `/rename`, `/reply` et `/status` ne sont pas annoncées par ACP. `/reply` fonctionne tout de même si on la tape,
  mais renvoie la citation en texte JSON au lieu de remplir la saisie de l’éditeur.
- `/done` est traitée à part dans ACP : elle compresse la conversation et signale le résultat. Si vous passez des instructions
  à la suite (`/done <instructions>`), l’agent compresse d’abord, envoie le statut de compression, puis traite les
  instructions comme un prompt normal.
- Deux noms annoncés ne sont pas reliés au distributeur partagé des commandes slash : `session` et `agents`. ACP les signale
  non pris en charge si on les invoque. Utilisez `session/new`/`session/load` d’ACP pour gérer les sessions côté client et `/status agents`
  pour l’activité.
- `/workflow` lance les workflows de taps par leur nom : `/workflow` seule les liste, `/workflow <name>` affiche une définition sans
  la lancer et `/workflow <name> <input>` la lance et renvoie sa sortie et son coût à la fin. Les fichiers de workflow
  sur disque passent toujours par la CLI `octomind workflow`.
- `/effort` accepte `low`, `medium`, `high`, `xhigh` ou `max` (l’indice de saisie annoncé ne montre que les trois premiers).
- Les éditeurs qui acceptent une saisie slash libre peuvent envoyer d’autres commandes enregistrées même absentes du menu ;
  une commande slash inconnue reçoit une réponse de commande non prise en charge au lieu d’atteindre le modèle.

Pour les clients acceptant une saisie slash libre :

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

La description annoncée de `/done` mentionne un commit automatique, mais son gestionnaire compresse la conversation (et, avec un plugin qui apprend des sessions, démarre l’extraction de leçons) ; il ne
fait pas de commit. `/done` avec instructions à la suite est propre à la voie du prompt.

### Exécution de commandes par programme

Au-delà du menu des commandes slash, les clients peuvent invoquer des commandes par programme avec la méthode d’extension ACP
`_octomind/command`. La requête porte `{ session_id, command, args }`
et la réponse renvoie `{ success, output, error }` avec une sortie JSON structurée. La valeur `command` doit inclure sa
barre oblique initiale :

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

Examinez `output.command_type` et les données propres à la commande en plus du `success` externe : une commande traitée peut renvoyer
une erreur dans sa sortie structurée. La méthode d’extension n’applique pas le comportement de suite `/done <instructions>`
de la voie du prompt.

## Remontée des coûts et de l’utilisation

Pendant qu’une session tourne, l’agent émet une notification `SessionInfoUpdate` portant une charge `_meta["octomind.usage"]` sur
la notification de session, avec `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`,
`cache_write_tokens` et `reasoning_tokens`. Les clients qui transmettent `_meta` peuvent afficher le coût et l’utilisation de tokens en direct.
Le bloc d’utilisation a cette forme (valeurs illustratives) :

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## Choix des outils par le rôle

Le rôle choisi règle les serveurs MCP demandés et les filtres d’outils ; c’est de la configuration, pas une limite de sécurité
à elle seule. Définissez les rôles locaux avec `[[roles]]` et des valeurs `name` exactes. Voir [Rôles](06-roles.fr.md) pour la configuration et la
[référence de configuration](../reference/03-config-reference.fr.md#réglages-à-la-racine) pour les restrictions de processus.

## Dépannage

**Agent introuvable :** assurez-vous que l’éditeur trouve l’exécutable et que le rôle demandé se résout. Vérifiez la disponibilité de la
CLI :

```bash
command -v octomind
octomind acp --help
```

**Pas de réponse ou blocage :**

- Pour le profil livré `octohub:auto`, lancez `octomind login` ; pour un modèle de fournisseur direct, assurez-vous que sa variable
  d’identifiants parvient au processus de l’éditeur
- L’éditeur peut avoir besoin d’hériter des variables d’environnement du shell
- Cherchez les erreurs d’exécution dans `~/.local/share/octomind/logs/acp-debug.log`

**Outils indisponibles :**

- Vérifiez que le rôle a les bons `server_refs` et `allowed_tools`
- Cherchez les détails d’erreurs structurés dans `~/.local/share/octomind/logs/acp-errors.jsonl`

**L’agent ne démarre pas du tout :**

- Les échecs d’initialisation du traçage ou du collecteur d’erreurs d’ACP utilisent `acp-init-errors.log`. Des échecs plus précoces de configuration ou de rôle peuvent tout de même atteindre
  stderr ; capturez le code de sortie de l’enfant et stderr dans votre client.

Les chemins ci-dessus sont les valeurs par défaut de macOS/Linux. Windows utilise `%LOCALAPPDATA%/octomind/logs/` ; `OCTOMIND_DATA_DIR` déplace
toute l’arborescence des données. Pour un shell utilisant l’emplacement par défaut :

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**Pourquoi une requête attend-elle pendant qu’un résultat en arrière-plan est traité ?** Les prompts, les commandes d’extension et le travail de boîte de réception partagent
des verrous d’exclusion propres à la session. Ils s’exécutent en série pour une session.

## Référence des sources

- [Options de lancement](../../src/commands/acp.rs)
- [Sessions, contenu des prompts, menu et injection MCP](../../src/acp/agent.rs)
- [Extension de commandes](../../src/acp/commands.rs)
- [Initialisation de la journalisation](../../src/acp/mod.rs)
- [Chemins de données](../../src/directories.rs)

## Voir aussi

- [Protocole ACP](../integration/02-acp-protocol.fr.md) : négociation complète, capacités et cycle de vie des sessions
- [Serveur WebSocket](../integration/01-websocket-server.fr.md) : autre transport d’intégration
- [Référence de la CLI](../reference/01-cli-reference.fr.md) : référence complète des commandes et options d’`octomind`
- [Commandes de session](../reference/02-session-commands.fr.md) : toutes les commandes de session interactive
