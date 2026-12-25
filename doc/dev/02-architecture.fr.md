# Architecture de l’environnement d’exécution d’agents IA Octomind

Suivez une requête de la configuration CLI aux sessions, outils MCP et plugins dans le runtime d’Octomind, avec ce guide pour contributeurs. Il
cartographie les limites d’exécution à préserver quand vous modifiez le code.

## Points d’entrée et mise en place des sessions

`src/main.rs` analyse la sous-commande clap et charge `Config` avant de répartir vers `src/commands/`. `octomind` seul utilise
les arguments par défaut de `run`.

| Mode | Gestionnaire de commande | Mise en place de session |
|------|-----------------|---------------|
| CLI interactive ou avec pipe | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| Workflow externe | `src/commands/workflow.rs` | processus enfants `octomind run --format jsonl` pilotés par `src/workflow/proc.rs` |

Tous les transports passent le rôle et un `SessionMode` à `init_session_services` dans `src/session/context.rs`, à l’intérieur de
`with_session_id`. Les appelants sont `init_session_runtime` de la CLI (interactif et pipe), `new_session` et
`load_session` d’ACP (pas `initialize`), et la liaison et le rechargement depuis le disque de WebSocket. Ajoutez-y l’état indexé par session et
libérez-le dans `cleanup_session`, pas dans un seul transport. Le travail de session lancé en tâche doit aussi passer par `with_session_id`.

L’élicitation MCP fait exception : chaque transport définit son répondeur selon la façon dont l’utilisateur peut répondre. La
CLI interactive le redéfinit à chaque changement de session. Voir [élicitation MCP](03-mcp-server-development.fr.md#élicitation)
pour la propriété du répondeur, le routage et le nettoyage.

Le chemin `run` de la CLI possède l’écouteur IPC de `octomind send` et les écouteurs de webhooks configurés. ACP et WebSocket
utilisent leurs propres transports et lancent des moniteurs de boîte de réception pour les événements asynchrones de planification et de jobs.

Démarrez une session ou choisissez un transport par ces points d’entrée (lancez chacun séparément) :

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` accepte un argument positionnel de rôle ou de tag, pas un message. Les prompts en pipe viennent de stdin ; `--format plain`
et `--format jsonl` choisissent explicitement la sortie non interactive. ACP attend un client qui parle son protocole stdio ; la
commande WebSocket attend des clients au lieu de lire un prompt dans le terminal. Pour les définitions de workflows, voir
[Workflows](../usage/09-workflows.fr.md).

### ACP hébergé et exécutions sans réponses

Une exécution de tap ou une entrée ACP dans `[[commands]]` passe par `run_acp_command` dans `src/acp/driver.rs`. Son `open_peer`
utilise `AcpCommand::parse` et `Agent::start` dans `src/acp/hosted.rs` pour servir la propre commande ACP de ce binaire sur
un autre thread par un pipe en mémoire, quand elle verrait le même environnement. Le même pilote lance un processus
enfant pour un autre exécutable, le sandboxing, `--resume-recent`, un autre répertoire de travail, un ID d’agent déjà hébergé
ou des réglages de lancement contradictoires pour un serveur MCP connecté de même nom (`runs_with_other_launch`).

Les agents hébergés partagent le processus, pas la session : ils utilisent des tables d’outils propres à la session et la télémétrie de session servie.
N’écrivez pas depuis ACP des drapeaux à l’échelle du processus dans l’hôte : `initialize` vérifie `on_agent_thread()`, et
`is_hosted()` reconnaît aussi les tâches de session hors de ce thread. Les diagnostics hébergés vont dans
`acp-debug.log`. Une panique d’un agent hébergé en mode release interrompt tout le processus, et ses connexions MCP restent ouvertes
jusqu’à la fin du processus.

`no_reply_section` dans `src/session/prompt.rs` injecte `<delegated_run>` pour les agents pilotés par Octomind, y compris
les agents hébergés et de tap, ou `<autonomy>` pour les autres exécutions non interactives ou JSONL, dont les étapes de workflow.
La CLI interactive, WebSocket et les sessions ACP d’IDE ordinaires ne reçoivent ni l’un ni l’autre. Le drapeau délégué vient de l’identité
du client ACP dans `initialize` ou de `is_hosted()` (voir `is_delegated` dans `src/agent/inputs.rs`).
Les deux sections partagent `NO_REPLY_RULES`. Modifiez et testez ces règles sur plusieurs modèles dans le runtime, pas dans les prompts
de tap, les compétences ou les étapes de workflow ; ceux-ci ne doivent préciser que les actions qui exigent une approbation explicite et
la valeur par défaut propre au domaine quand l’approbation ne peut pas être demandée.

## Configuration et rôles

`Config::load` dans `src/config/loading.rs` choisit le chemin de configuration, met ce fichier à niveau si nécessaire, puis fusionne tous les fichiers
TOML de son répertoire. `config.toml` se charge en premier, puis les voisins ordinaires par ordre alphabétique, et les fichiers `mcp-*.toml` en dernier.
Les tables sont fusionnées en profondeur ; les tableaux de tables sont concaténés et gardent la dernière entrée complète de chaque `name` ; les tableaux de scalaires remplacent
les précédents. Viennent ensuite la désérialisation, la construction de la table des rôles et la validation. `OCTOMIND_CONFIG_PATH` sélectionne un fichier ainsi que
le répertoire qui le contient ; il ne charge pas ce seul fichier isolément.

`Config::get_merged_config_for_role` dans `src/config/merge.rs` sélectionne les serveurs référencés par le rôle ou correspondants par
`auto_bind` en chaîne exacte. Une liste `allowed_tools` de rôle non vide filtre les `server_refs` explicites. Pour les serveurs ajoutés
par `auto_bind`, la résolution peut ajouter `"<server>:*"` à cette liste, mais cela ne contourne ni le filtre `tools` du serveur
ni la liste d’autorisation globale `[mcp].allowed_tools`. Gardez le filtre global séparé d’une fusion à l’autre.
Supprimez un serveur quand les filtres ne lui accordent aucun outil ; une liste `tools` de serveur vide signifie *tous*, pas *aucun*.

Les rôles de la CLI interactive reçoivent normalement une surcouche pour `schedule` et `monitor` ; les chemins pipe, ACP et WebSocket gardent
la fusion de rôle ordinaire. Quand un rôle rédigé a une table immuable d’attributions outil-serveur, ni l’auto-liaison, ni une nouvelle
fusion, ni les surcouches ne peuvent élargir ces attributions.

Par exemple, ajoutez ce rôle à un `roles.toml` voisin dans votre répertoire de configuration. La définition complète du rôle est nécessaire quand
vous remplacez une entrée de même nom ; les noms correspondent exactement.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### Usages des modèles

Octomind fait des requêtes aux modèles pour deux usages, représentés par `ModelPurpose` dans `src/providers.rs`. L’énumération garde une
variante `Supervisor`, qui fait partie du contrat avec le hub Octomind ; aucun code d’octomind ne l’envoie désormais.

| Usage | Propriétaire de la configuration | Appelants typiques |
|---------|---------------------|-----------------|
| Principal | `[model]`, avec profil de rôle et surcharges de nom à l’exécution | requêtes normales de session et d’étapes de workflow |
| Compression | `[compression.model]` | compression de la conversation |

Le profil `[model]` complet est la base d’héritage. Les tables de rôle et `[compression.model]`
sont des surcharges partielles. La valeur livrée par défaut pour les deux usages est `octohub:auto`, authentifiée par `octomind login`
comme montré plus haut. `src/config/model.rs` résout les champs manquants d’une surcharge à partir du profil principal ; la valeur
par défaut explicite de la compression vient de `config-templates/default.toml`. Un plugin comme Besydr utilise ses propres réglages de modèle.

## Activation MCP et routage des outils

Le runtime route ces serveurs intégrés :

| Serveur | Surface d’outils |
|--------|--------------|
| `core` | Code mode (`code` et recherche dans le catalogue) ; `recall` quand l’attention ou la gouvernance de l’attention est activée ; `context` dans une session déléguée |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | gestion de `mcp`, `skill`, `capability` |
| `local` | Outils exécutables du projet sous `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` démarre les serveurs stdio et HTTP configurés et signale la progression.
`tool_map::initialize_tool_map` associe ensuite chaque nom d’outil visible à la configuration de son serveur. Un appel passe par
`execute_tool_call` et `try_execute_tool_call` ; les appels intégrés atteignent `route_builtin_tool`, les appels externes sont
transmis par `mcp::server::execute_tool_call`.

Il existe deux inventaires. `get_available_functions` renvoie tous les outils appelables et sert au routage et à l’affichage.
`get_model_functions` renvoie ce qui est envoyé au modèle. Avec `[mcp] code_mode` activé (par défaut), ce sont les outils intégrés
et, quand la session a des outils externes, `code`. Les noms des outils externes forment un catalogue dans la description de `code`.
Quand ce catalogue dépasse `mcp_response_tokens_threshold` tokens (20000 par défaut, `0` supprime la limite),
`src/mcp/code/mod.rs` envoie à la place une liste des serveurs et ajoute l’outil `search_tools` ; les scripts peuvent aussi
consulter un serveur avec `help("server")`. Les appels d’outils d’un script repassent par
`execute_tool_call`, les garde-fous et le contrôle `tool.before` s’appliquent donc à chacun.

Les serveurs MCP dynamiques mettent à jour la table des outils à l’exécution. Leurs registres sont indexés par session quand un contexte de session
est actif, et les contrôles d’exécution refusent un outil dynamique appartenant à une autre session. Les outils exécutables locaux au projet
sous `<workdir>/.agents/tools/` utilisent le serveur synthétique `local` et sont revalidés par rapport au répertoire de travail courant.

## Contexte de session et entrées asynchrones

`src/session/context.rs` indexe par ID de session la boîte de réception, l’état des exécutions de tap, les compétences, les planifications, les rôles privés de tap, les serveurs
MCP dynamiques et d’autres services d’exécution. Les sessions ACP et WebSocket concurrentes ne partagent ainsi pas leurs
files logiques, même quand les connexions MCP sous-jacentes sont partagées. `target_tool_map` dans `src/mcp/tool_map.rs`
peut partager la table du processus pour des configurations identiques ; les sessions hébergées et les sessions à configuration d’outils différente
utilisent leurs propres tables.

L’entrée externe asynchrone arrive dans `src/session/inbox.rs` comme un `InboxMessage` avec une source typée : planification,
moniteur, agent ou job en arrière-plan, exécution de tap, compétence, injection, webhook, hook de garde-fou ou validateur. Les notes de plugin ont des
chemins distincts ; ce ne sont pas toutes des messages de boîte de réception. Les boucles du démon CLI, d’ACP et de WebSocket vident la file et exécutent
le même pipeline de réponse IA pour chaque tour injecté.

Pour un démon CLI, laissez la première commande en marche et envoyez depuis un autre terminal :

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Les sockets IPC Unix se trouvent sous `$XDG_RUNTIME_DIR/octomind` ou dans le répertoire temporaire du système avec un suffixe UID ; Windows
utilise des pipes nommés. Ils sont locaux à l’hôte, même si les données persistantes sont partagées (`src/directories.rs`,
`src/commands/send.rs`).

### Tours utilisateur et appels d’outils asynchrones

Un tour traite d’abord les commandes slash, puis lance l’activation des compétences sur l’entrée utilisateur avant que le prompt n’atteigne les
garde-fous, le pipe, les workflows et les couches. Gardez `run_activation` dans les deux boucles CLI, `prompt` d’ACP,
`handle_user_message` de WebSocket et les tours utilisateur de la boîte de réception dans `add_inbox_batch`. Les capacités de tap en ligne activent aussi les compétences.
Commencez par `src/session/chat/session/api_executor.rs` pour les requêtes au modèle et `src/session/chat/response.rs` pour le
traitement des réponses, la boucle d’outils et `run_validators`.

Les appels d’outils éligibles qui durent plus que `mcp.async_yield_seconds` peuvent continuer comme jobs en arrière-plan (`0`,
la valeur par défaut, désactive cela).
`src/session/chat/response/async_calls.rs` possède la logique de cession, de relais, de reçu en cours et de `wait`.
Les résultats sont stockés dans `src/session/background_jobs.rs` et rejoignent la transcription via
`add_late_tool_results` dans `src/session/chat/response/tool_execution.rs`. `project_async_results` dans
`src/providers.rs` les met en forme pour les fournisseurs avec ou sans prise en charge asynchrone native.

### Surfaces de sortie

Les puits de sortie dans `src/session/output.rs` utilisent `ServerMessage` du `src/protocol.rs` central, indépendamment de la
feature `server` :

- `SilentSink` jette les événements structurés, car le rendu CLI se fait à part.
- `JsonlSink` sérialise un message serveur par ligne sur stdout.
- `WebSocketSink` transmet les messages serveur par un canal.

ACP traduit les mêmes événements internes en notifications ACP `session/update` et métadonnées d’extension au lieu de
sérialiser du JSON WebSocket sur stdout.

## Persistance et compression

Chaque session utilise un journal JSONL en ajout seul, compressé en zstd, résolu par `src/session/logger.rs`.
`src/session/persistence.rs` rejoue les résumés, messages, enregistrements de commandes, points de compression et de restauration et les
connaissances conservées. Les modules de plan et de planification restaurent séparément leurs instantanés depuis le même journal.

L’orchestrateur de compression est `check_and_compress_conversation` dans `src/session/chat/conversation_compression/`.
Les compressions automatiques attendent normalement que le contexte dépasse un niveau de tokens qu’Octomind adapte (la ligne de
déclenchement). Une tâche du plan terminée, ou un cache de prompts expiré quand vous envoyez un nouveau message, peut en lancer une plus tôt.
Un délai de refroidissement peut retarder une compression, sans toutefois dépasser la limite de contexte. `/done` utilise le même
moteur avec `CompressionTrigger::Done`. Une compression réussie écrit un `COMPRESSION_POINT`, stocke le nouvel état, garde
une quantité limitée de connaissances critiques et conserve normalement une archive sans perte de ce que le résumé laisse de côté.
PACT est le mode de compression qu’activent `compression.attention.enabled` ou `compression.attention.governance.enabled` (le second est
activé par défaut). Dans
`conversation_compression/apply.rs`, une compression PACT optionnelle abandonne si la vérification de l’archive échoue ; une
compression forcée peut continuer après un échec de stockage, sans rappel exact pour ce cycle.

Dans la session interactive `architecture-notes` ci-dessus, terminez la tâche, compressez la conversation puis quittez :

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` dispose à la fois de l’interception de prompt CLI/ACP et d’un gestionnaire de commande partagé pour les messages de commande
d’extension ACP et de WebSocket. Voir [Compression](../usage/08-compression.fr.md) pour le comportement vu par l’utilisateur.

### Plugins et observabilité

La supervision et l’apprentissage ne font pas partie d’octomind. Un plugin est un programme distinct auquel octomind envoie des événements (début de
session, chaque prompt, avant et après les appels d’outils, fin de tour) et dont il applique les réponses ; l’hôte est
`src/plugins/` et l’entrée de configuration `src/config/plugins.rs`. Une nouvelle configuration liste un plugin, Besydr. Les éléments qu’octomind
a conservés de l’ancien superviseur intégré sont `src/session/accounting/`, `src/session/self_report.rs`,
`src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`,
`src/acp/handback.rs` et `src/plugins/workdir.rs`. Voir [Plugin Besydr](../usage/14-supervisor.fr.md) et
[Apprentissage](../usage/13-learning.fr.md) pour le côté utilisateur.

Octomind conserve l’arrêt strict `max_identical_rounds`, les garde-fous, la compression et l’état du plan (affiché par `/plan`).
Ne déduisez pas le contenu d’un puits d’observabilité à partir d’un autre :

- **Comptabilité :** `src/session/accounting/` suit les dépenses faites pour le compte d’une session par des plugins et des
  compressions en arrière-plan, affichées dans `/info` et dans la section `supervisor_accounting` de l’enregistrement de coût.
- **Persistance :** `SessionInfo` dans `src/session/mod.rs` est l’enregistrement de session persisté. N’y ajoutez une métrique que
  si elle doit survivre à un redémarrage ; utilisez `#[serde(default)]` et couvrez la reprise. L’état éphémère peut rester indexé par session.
- **Télémétrie :** `Event` dans `src/telemetry.rs` définit le schéma anonyme sur le réseau. Utilisez `record_count` avec une variante
  `Count` fixe, pas une chaîne de la configuration utilisateur. Une ligne `SessionScope::Served` prend les compteurs de sa session locale à la tâche
  dans `record_session` ; la ligne `Process` prend le reste. Pour un nouveau champ, vérifiez le producteur et la liste d’autorisation
  des champs côté récepteur dans `../octomind-api/app/src/Telemetry/EventModel.php`. Auditez la sortie de la CLI et le changement de session, la
  déconnexion ACP, la fermeture WebSocket, la sortie et l’arrêt du serveur, et la télémétrie des workflows (`record_workflow`).
  Le hook de panique écrit une ligne d’erreur avec `error_kind = "panic"` et une `location` limitée aux sources dans
  `telemetry-crashes.jsonl`, que l’exécution suivante envoie ; n’y enregistrez jamais un chemin utilisateur.

```text
/info
```

## Dépannage et limites d’erreurs

- Les couches de commandes et de mise en place utilisent `anyhow::Result` avec des erreurs contextuelles.
- Les échecs de paramètres et d’outils MCP renvoient `Ok(McpToolResult::error(...))` pour que le modèle reçoive une erreur d’outil récupérable.
- Le routage central ou l’annulation peuvent renvoyer un `Err` dur, que le pipeline de réponse fait remonter à la limite du transport.
- ACP réserve stdout et stderr au trafic du protocole ; le traçage et les erreurs structurées du protocole vont dans des fichiers du
  répertoire de journaux d’Octomind.

Quand un outil manque, examinez les `server_refs` du rôle, le tag `auto_bind` exact et `allowed_tools`, puis le mappage
dans `src/mcp/tool_map.rs`. Dans une session, commencez par :

```text
/mcp
/loglevel debug
```

Quand vous ajoutez un état de session, trouvez tous les chemins d’initialisation et de nettoyage avant de modifier :

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Organisation des sources

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

Les tests se trouvent en général dans des fichiers voisins `*_tests.rs` et sont rattachés par une déclaration explicite de module
`#[path = "..."]`.

## Dépendances principales

- `octolib` : implémentations des fournisseurs, métadonnées des modèles et embeddings locaux
- `rmcp` : clients MCP et types du protocole
- `agent-client-protocol` : types ACP et boucle de connexion stdio
- `tokio` : runtime asynchrone, tâches, processus, réseau et canaux
- `clap` : analyse de la CLI
- `serde`, `serde_json` et `toml` : sérialisation de la configuration et du protocole
- `hyper` : serveur HTTP de webhooks
- `tokio-tungstenite` : transport WebSocket
- `crossterm` : zone de saisie interactive du terminal (touches brutes, collage entre crochets, redessin des lignes en direct)

## Voir aussi

- [Compiler depuis les sources](01-building-from-source.fr.md)
- [Développement de serveurs MCP](03-mcp-server-development.fr.md)
- [Ajouter un moteur](06-adding-an-engine.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Intégration ACP](../integration/02-acp-protocol.fr.md)
- [Serveur WebSocket](../integration/01-websocket-server.fr.md)
