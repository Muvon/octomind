# Sortie structurée : JSON Schema et JSONL pour les réponses de LLM

Consommez l’activité d’une session Octomind en JSONL et demandez des réponses de modèle conformes à un JSON Schema, lisibles par machine.
Ce guide s’adresse aux scripts et aux clients.

Les deux options font des choses différentes : `--format jsonl` affiche ce que fait la session sous forme d’événements JSON ; `--schema`
demande au modèle de répondre selon la forme de votre JSON Schema. WebSocket et ACP exposent l’activité par leurs propres protocoles.

## Prendre en main le JSONL

La commande `run` prend une option `--format` à deux valeurs acceptées :

- `plain` — sortie terminal mise en forme pour un humain (par défaut).
- `jsonl` — un objet JSON par ligne (JSON Lines) sur stdout.

Toute autre valeur est refusée par l’analyseur d’arguments avant le démarrage de la session.

`--format jsonl` fait passer Octomind en mode non interactif : il lit le prompt sur **stdin** et diffuse la
session en JSONL.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Sans tag, la valeur par défaut configurée est utilisée (livrée comme `assistant`) :

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Remarques :

- Parmi les sous-commandes qui servent des sessions, `--format` appartient à `run` ; `server` et `acp` utilisent leurs protocoles. La
  commande distincte `workflow` accepte aussi `--format`, où seul `jsonl` produit des événements sur stdout.
- Pour les exécutions ponctuelles ordinaires, `--format` exige un stdin en pipe. Sans `--format`, un stdin redirigé démarre aussi une
  exécution non interactive, en sortie plain. Un pipe vide est refusé. `--format jsonl --daemon` peut démarrer sans
  prompt initial quand stdin est un terminal.
- La valeur par défaut est `assistant` (un agent de tap du tap intégré par défaut `muvon/tap`) ; la configuration d’origine
  livre aussi les rôles locaux `task_refiner`, `task_researcher` et `reduce`. (Voir la [référence
  de la CLI](../reference/01-cli-reference.fr.md) pour toutes les options et [Rôles](06-roles.fr.md) pour les noms.)

## Ce que contient le flux JSONL

Chaque ligne contient un objet JSON. Les événements de session utilisent `type`. Une commande slash envoyée par pipe
peut renvoyer à la place un résultat avec `command_type` au premier niveau. Le tableau répertorie les événements de
session.

| `type` | Signification | Champs principaux |
|--------|---------|-----------|
| `assistant` | Texte de réponse de l’assistant | `content`, `session_id` |
| `thinking` | Contenu de raisonnement ou de réflexion du modèle (séparé de la réponse) | `content`, `session_id` |
| `tool_use` | L’agent va appeler un outil | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | Résultat d’un appel d’outil | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | Comptage des tokens et du coût | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | État ou information non critique | `message`, `session_id?`, `data?` |
| `error` | Message d’erreur | `message`, `request_id?` |
| `retry` | Un appel au modèle qui a échoué va être retenté ; le tour n’est pas terminé | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | Notification transmise par un serveur MCP | `server`, `method`, `params`, `tool_id?` |
| `skill` | Événement du cycle de vie d’une compétence (`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | Événement du cycle de vie d’un comportement généré | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | Un message non utilisateur injecté dans la boucle (planification, moniteur, agent ou job en arrière-plan, exécution de tap, compétence, webhook, garde-fou, …) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost` est toujours un nombre. Une requête dont le prix est inconnu compte pour `0`, et l’événement porte alors
`unpriced: true`.

Le transport WebSocket envoie en plus `ack` pour une trame client valide, avec les identifiants de corrélation de requête et
de session. Un `run --format jsonl` en pipe n’a aucune trame WebSocket entrante dont accuser réception.

Événements illustratifs d’une exécution `jsonl` (un objet par ligne physique) :

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

Pour diffuser chaque message de l’assistant, filtrez avec `jq` (à installer séparément) :

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

Pour n’obtenir que le dernier message de l’assistant d’une exécution ponctuelle terminée, collectez les événements et prenez le dernier :

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

Cela attend EOF, utilisez donc le filtre en flux pour les sessions démon. Vérifiez le code de sortie du producteur ainsi que les
éventuels événements `error` ; les échecs avant l’initialisation de la session peuvent apparaître sur stderr.

### Commandes slash envoyées par pipe

Utilisez les deux champs pour classer les lignes. Pour une nouvelle session `notes` avec une requête au modèle,
cet exemple affiche `assistant`, `cost`, `cost`, puis `list` et `effort`.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

Les deux commandes se terminent dès que le résultat est affiché. N’attendez donc pas d’événement `cost` final.
WebSocket place les résultats dans `status.data`. Voici quelques champs des résultats de la CLI :

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### Lire le coût total de la session

Une exécution ponctuelle peut émettre un autre événement `cost` en se terminant. Lisez le fichier jusqu’au bout et
retenez la dernière valeur de `session_cost` pour chaque `session_id`. N’additionnez pas ces cumuls. Pour l’unique
session ci-dessus, ce filtre suffit :

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

Si la requête coûte 0,01 USD, deux relevés de `0.01` indiquent toujours un total de 0,01 USD. Après `--resume`,
soustrayez le cumul précédent pour estimer le coût du nouveau tour (`0.02 - 0.01 = 0.01` USD).

## Application du schéma (`--schema`)

Enregistrez ce schéma sous `todos.schema.json` :

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

Passez le fichier à `octomind run` pour demander des réponses de cette forme :

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- Le schéma est joint aux requêtes au modèle pendant tout ce processus, y compris les suites après les outils et les tours démon.
  Les événements d’activité gardent leur forme externe habituelle ; une chaîne `assistant.content` porte la réponse du modèle.
- Le fournisseur de votre modèle doit déclarer la prise en charge de la sortie structurée, sinon l’exécution échoue au démarrage. Cette déclaration vient de
  la bibliothèque de fournisseurs avec laquelle Octomind est construit ; elle ne garantit pas que toutes les routes appliquent le schéma.
- Comme `--model`, le schéma est une **surcharge à l’exécution** : il n’est pas persisté avec la session, repassez-le à la
  reprise.
- Le fichier doit s’analyser comme du JSON avec un objet à la racine ; Octomind ne compile pas le schéma complet au chargement. Un
  exemple prêt à l’emploi est livré dans [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).
- `--schema` n’existe que sur `octomind run` : les messages d’ouverture de session WebSocket et ACP n’acceptent pas de schéma.

Une réponse réussie conforme au schéma reste enveloppée dans un événement :

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

Décodez la réponse séparément de son enveloppe d’événement :

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

À la reprise, fournissez de nouveau le schéma :

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

Validez les réponses contre votre schéma dans votre propre application. La vérification au démarrage et l’analyse JSON ne garantissent pas
que chaque réponse respecte le schéma.

La compression vérifie cela séparément : si le fournisseur indique qu’il applique les schémas pour le modèle, la compression envoie un schéma JSON
strict ; sinon elle demande du XML et l’analyse localement. Voir [Compression
du contexte](08-compression.fr.md) pour la configuration.

## Clients bidirectionnels

Démarrez l’un des modes serveur pour un client qui doit envoyer des tours supplémentaires :

```bash
octomind server --host 127.0.0.1 --port 8080
```

Ou laissez un client ACP lancer :

```bash
octomind acp
```

WebSocket utilise la même famille d’événements que le JSONL. Envoyez une trame de session, attendez son état, puis envoyez un message utilisateur :

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

Un `ack` confirme l’acceptation d’une trame valide, pas l’achèvement de son travail. Utilisez `request_id` pour corréler les accusés de réception et les
erreurs, et `session_id` pour les événements de session. Les connexions de navigateur exigent un `--allow-origin` correspondant :

```bash
octomind server --allow-origin http://localhost:3000
```

ACP traduit l’activité en mises à jour natives de session et accepte les requêtes `_octomind/command`. Voir l’[intégration aux
éditeurs](12-editor-integration.fr.md) pour une charge utile de commande complète. Aucun des deux transports n’accepte de schéma à la création
de session.

## Questions fréquentes

**Pourquoi la réponse est-elle toujours une chaîne ?** `--schema` donne sa forme à la réponse dans `assistant.content` ; analysez cette chaîne comme
du JSON. L’enveloppe d’événement ne change pas.

**Pourquoi le démarrage refuse-t-il mon schéma ?** Vérifiez que le fichier est lisible, contient du JSON valide et un objet au premier niveau. Si
le modèle ne signale pas de sortie structurée, choisissez un modèle compatible avec `--model`.

**Pourquoi un pipeline semble-t-il avoir réussi alors qu’Octomind a échoué ?** Dans Bash, activez `pipefail` pour qu’un filtre en aval ne
masque pas un producteur en échec :

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## Références dans le code source

- [CLI et stdin](../../src/commands/run.rs)
- [Charges utiles des événements](../../src/protocol.rs)
- [Chargement du schéma et contrôle de capacité](../../src/session/completion.rs)
- [Choix JSON/XML pour la compression](../../src/session/chat/conversation_compression/ai.rs)

## Voir aussi

- [Référence de la CLI](../reference/01-cli-reference.fr.md)
- [Workflows](09-workflows.fr.md)
- [Compression du contexte](08-compression.fr.md)
- [Intégration aux éditeurs](12-editor-integration.fr.md)
- [Serveur WebSocket](../integration/01-websocket-server.fr.md)
