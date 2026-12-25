# Développement de serveurs MCP : créer un serveur MCP intégré en Rust

Ajoutez un serveur MCP intégré en Rust quand vous étendez Octomind lui-même, des définitions d’outils et du routage à la
vérification. Ce guide pour contributeurs couvre aussi l’activation par rôle, la gestion des erreurs et un exemple complet.

## Quand ajouter un nouveau serveur

Ajoutez un serveur intégré quand il vous faut :

- Une intégration poussée avec les rouages d’Octomind (état de session, configuration)
- Une fonctionnalité qui n’a pas de sens comme processus externe
- Des outils qui exigent l’accès au coordinateur MCP

Pour les outils externes, utilisez un serveur `stdio` ou `http` configuré ; voir [Outils MCP](../usage/07-mcp-tools.fr.md). Pour un script
de projet, voir [Outils locaux](../usage/17-local-tools.fr.md).

> Terminologie : le code définit un outil avec la structure `McpFunction` (un `name`, une `description` et des
> `parameters` en JSON Schema), et appelle l’invocation à l’exécution un `McpToolCall` qui renvoie un `McpToolResult`. La « fonction » est la
> définition statique ; l’« outil » est la surface appelable à l’exécution.

> Plus petite référence à copier : lisez `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs` et la façon dont le serveur `core` est
> branché dans `src/mcp/mod.rs`. La planification est faite par un plugin et n’est pas un exemple de définition d’outil.

## Serveurs intégrés

Trois serveurs intégrés sont livrés comme entrées `[[mcp.servers]]` dans `config-templates/default.toml` (`core`,
`orchestration`, `runtime`) :

| Serveur | Emplacement | Outils |
|--------|----------|-------|
| `core` | `src/mcp/core/` | `recall` quand l’attention ou la gouvernance de l’attention est activée ; `context` dans une session déléguée |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

`filesystem` est référencé par des rôles livrés mais n’est pas déclaré dans le tableau de serveurs par défaut. Les surfaces d’outils externes viennent
du tap ou de la capacité résolus, ou de votre configuration ; examinez les schémas découverts au lieu de supposer une liste
d’outils fixe (`src/agent/registry.rs`, `src/mcp/server.rs`).

## Guide étape par étape

### 1. Créer le module du serveur

L’exemple ci-dessous ajoute `text_metrics`, qui expose `text_length` pour compter les valeurs scalaires Unicode d’une chaîne. Ces
noms sont du code d’exemple à implémenter, pas des outils déjà livrés.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

Commencez chaque nouveau fichier Rust par l’en-tête Apache 2.0 du dépôt.

### 2. Implémenter `get_all_functions()`

Renvoyez une liste de définitions `McpFunction`. Le champ `parameters` est un JSON Schema construit avec `serde_json::json!`.
`get_recall_function()` dans `src/mcp/core/recall.rs` est l’exemple actuel le plus petit :

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

Si votre liste de fonctions dépend de la configuration, prenez `&Config` directement, comme montré sous [Fonctions dépendant
de la configuration](#fonctions-dépendant-de-la-configuration).

### 3. Enregistrer le listage, le routage et la table des outils

Ajoutez une déclaration de module et **trois** bras de match : le listage et l’exécution dans `src/mcp/mod.rs`, plus le mappage dans
`src/mcp/tool_map.rs`. Un branchement limité au listage ou à l’exécution laisse un outil indisponible ou non routable.

**(a)** Déclarez le module près des autres lignes `pub mod` (`src/mcp/mod.rs`) :

```rust
pub mod text_metrics;
```

**(b)** Ajoutez un bras de listage dans `server_functions_for` pour que l’outil soit proposé au modèle. Pour un serveur sans état,
utilisez la fonction utilitaire de cache `get_filtered_server_functions` :

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** Ajoutez un bras d’exécution dans `route_builtin_tool` (`src/mcp/mod.rs`) qui appelle votre fonction d’exécution et
convertit une erreur dure en résultat d’erreur souple :

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** Ajoutez le bras intégré dans `build_tool_server_map_impl` dans `src/mcp/tool_map.rs` :

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

Les deux tables utilisent le premier serveur configuré pour un nom d’outil en double. Choisissez un nom distinct pour éviter les collisions
(`build_tool_server_map` et `build_tool_server_map_impl`).

### 4. Implémenter l’exécution de l’outil

Les fonctions d’exécution prennent le `&McpToolCall` (qui porte `tool_name`, `parameters` et `tool_id`) et en général
`&Config`. Elles renvoient `anyhow::Result<McpToolResult>`. Lisez les paramètres dans `call.parameters` :

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

Références existantes pour les signatures exactes :

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**Contrat de gestion des erreurs :**

- **Échecs souples, vus par l’utilisateur** (paramètre manquant, entrée invalide, rejet au niveau de l’outil) : renvoyez
  `Ok(McpToolResult::error(name, tool_id, msg))`. Le modèle voit le texte d’erreur et peut réessayer.
- **Les échecs inattendus du gestionnaire** doivent aussi être convertis en `Ok(McpToolResult::error(...))` à la limite du gestionnaire.
  `route_builtin_tool` enveloppe par précaution un `Err` renvoyé, mais une implémentation d’outil ne doit pas compter sur ce repli
  pour les échecs normaux.

### 5. Enregistrer dans la configuration

Enregistrez votre serveur dans `config-templates/default.toml` quand vous le livrez. Pour une exécution de développement, ajoutez ce qui suit à un
fichier voisin `mcp-text-metrics.toml` de votre répertoire de configuration après avoir compilé le nouveau gestionnaire. `auto_bind` l’active pour le
tag de rôle exact indiqué :

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` signifie que **tous** les outils de ce serveur sont exposés. Un tableau non vide filtre par nom exact ou par motif de préfixe
terminé par `*` (`is_tool_allowed_by_patterns`), par exemple `tools = ["text_*"]`. L’activation d’une capacité à l’exécution (l’outil
`capability` avec `action = "enable"`) peut débloquer des outils que ce filtre masque.

Vous pouvez aussi lier le serveur par les `server_refs` et `allowed_tools` d’un rôle. Ajoutez ce nouveau rôle à un
`roles.toml` voisin dans votre répertoire de configuration :

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

La seule déclaration d’un serveur ne l’active pas pour tous les rôles. N’ajoutez pas d’entrée `[[roles]]` partielle en double :
une entrée de même nom remplace le rôle entier.

```bash
octomind config --validate
octomind run developer
```

Dans cette session :

```text
/mcp
Use text_length to count the characters in "hello".
```

Le gestionnaire reçoit cette forme interne de `McpToolCall` et renvoie le texte `5` :

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. Faire remonter des indications en cas de mauvais usage (optionnel)

Il n’y a pas de table statique d’indications à déclarer. Pour orienter le modèle quand il utilise mal un outil, poussez une indication de façon impérative depuis
votre fonction d’exécution :

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

Les indications sont propres à la session, dédoublonnées et vidées une fois par tour d’outils par la couche session (`drain_hints()`), puis
injectées en un seul message au rôle utilisateur ; elles guident ainsi le modèle sans polluer les chaînes de résultats des outils
(`src/mcp/hint_accumulator.rs`).

## Conformité au protocole

Tous les outils doivent suivre le protocole MCP :

- Renvoyer `McpToolResult::error(...)` au lieu de paniquer.
- Valider tous les paramètres avec des messages d’erreur clairs.
- Gérer proprement les paramètres manquants, vides ou de mauvais type.
- Les outils de longue durée peuvent accepter un jeton d’annulation. Sinon l’annulation est appliquée de façon centrale par
  `try_execute_tool_call`, qui met votre future en concurrence avec le
  signal d’annulation via `tokio::select!`. `execute_recall` et `execute_tap_command` ne prennent aucun jeton.
- `McpToolResult` est une enveloppe interne avec `tool_name`, `tool_id` et un `CallToolResult` rmcp imbriqué.
  Renvoyez les fonctions utilitaires de succès ou d’erreur ; le résultat de protocole imbriqué porte les blocs de contenu et un `isError` optionnel.
  La répartition intégrée se fait dans le processus, cette enveloppe n’est donc pas elle-même une réponse JSON-RPC externe.

### Renvoyer des métadonnées avec le texte

Pour joindre des métadonnées structurées à un résultat réussi, utilisez `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`. Les métadonnées sont stockées dans le `structured_content` du résultat ; `extract_content()` les ajoute au texte sous forme de
bloc `[Metadata: ...]` (`src/mcp/mod.rs`). Par exemple, ceci peut remplacer le retour de succès dans `text_length` :

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## Tests

Construisez un vrai `McpToolCall` et passez-le à votre fonction d’exécution. Gardez le corps des tests dans un fichier voisin, selon la
convention du dépôt. Le module de production ne fait que le déclarer :

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

Dans `text_metrics_tests.rs`, ajoutez en tête le même en-tête de licence et vérifiez à la fois un travail réussi et des paramètres invalides.
`is_error()` est une méthode :

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

Après avoir ajouté le module d’exemple et le branchement, lancez :

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

Vérifiez aussi que l’outil est listé et routé par le rôle configuré avec l’exemple de session ci-dessus ; les seuls tests unitaires du
gestionnaire n’exercent pas les trois bras d’enregistrement.

## Questions fréquentes

| Symptôme | À vérifier |
|---------|-------|
| L’outil n’apparaît jamais | Les deux bras de listage, `server_refs`/`auto_bind` du rôle et les filtres d’outils |
| Un outil listé ne s’exécute pas | `route_builtin_tool` et `build_tool_server_map_impl` |
| Le mauvais serveur traite l’appel | Noms d’outils en double ; le premier serveur configuré l’emporte |
| `recall` est absent | L’attention et la gouvernance sont désactivées, ou le rôle exclut `core` |
| Un serveur externe ne démarre pas | Commande ou URL, substitutions d’environnement manquantes et stderr capturé |

Utilisez les diagnostics de session avant de modifier le routage :

```text
/mcp
/loglevel debug
```

## Schémas de référence

### Fonctions dépendant de la configuration

Voir `core::get_all_functions(config)` pour une liste d’outils qui dépend de la configuration.

### Mise en cache des fonctions

Les listes de fonctions intégrées sans état sont mémoïsées par `get_filtered_server_functions(...)`, qui met en cache par clé
`server_type` + outils autorisés dans `INTERNAL_FUNCTION_CACHE` (`src/mcp/mod.rs`). Les listes actuelles de `runtime` et
`orchestration` utilisent ce cache. Les serveurs dépendant de la configuration (comme `core`) le contournent et appellent
`get_all_functions(config)` à chaque fois. `clear_function_cache()` vide le cache pour les tests ou les changements de configuration.

### Délais et annulation

`timeout_seconds` est un champ de serveur, pas `config.timeout`. Les appels MCP externes utilisent une échéance d’inactivité rafraîchie par les notifications
de progression dans `src/mcp/client.rs`. Le routage intégré fournit l’annulation, mais n’enveloppe pas automatiquement chaque
gestionnaire dans ce délai de serveur. Les appels externes ont aussi un plafond absolu de vingt fois le délai d’inactivité. Les deux sont suspendus
pendant que l’utilisateur répond à une élicitation pour l’appel (voir plus bas). Un outil intégré qui possède une opération longue doit implémenter son
échéance et renvoyer une erreur souple à son expiration ; copiez sa durée depuis la configuration résolue du serveur.

Cette enveloppe est un exemple complet autour du gestionnaire ci-dessus ; appelez-la depuis le bras d’exécution si vous avez besoin de cette politique :

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### Contrôles de propriété de session pour les outils dynamiques

Si vous ajoutez des outils dynamiques ou enregistrés à l’exécution (par exemple des outils de serveurs dynamiques), sachez que
`execute_tool_without_cancellation` (`src/mcp/mod.rs`) impose la propriété de session : la table globale des outils peut contenir des outils
enregistrés par d’autres sessions, elle vérifie donc dans un contexte de session qu’un outil dynamique est défini par la configuration ou
appartient à la session courante, et renvoie sinon une erreur « belongs to another session ». Les outils intégrés statiques
(`recall`, `tap`, `schedule`, etc.) et les outils locaux au projet sous le serveur synthétique `local` contournent ce contrôle.

### Capture du stderr des serveurs

Pour les serveurs stdio, les lignes de stderr sont recueillies dans une table privée `SERVER_STDERR` (`Arc<RwLock<HashMap<String,
StderrBuffer>>>` dans `src/mcp/process.rs`) par des tâches de lecture en arrière-plan et remontées dans les diagnostics d’initialisation. Il
n’y a pas d’accesseur public `get_server_stderr`.

### Progression de l’initialisation

Pour faire remonter la progression à l’interface, passez un callback à `initialize_servers_for_role_with_callback(config,
Some(&callback))` (`src/mcp/mod.rs`). Il reçoit `McpInitProgress::Starting { servers }` avant l’initialisation et
`McpInitProgress::Completed { server, success, function_count }` à mesure que chaque serveur externe termine. Les serveurs intégrés ne demandent
aucun démarrage de processus. Par exemple, dans une fonction async renvoyant `anyhow::Result<()>` :

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### Contexte de session pour les serveurs externes

Les serveurs externes reçoivent la session appelante dans `capabilities.experimental.session` (`build_client_info` dans
`src/mcp/client.rs`). Les connexions modernes (2026-07-28) le portent dans le `_meta` de chaque requête ; les anciennes le portent
une fois dans `initialize`. Une connexion à un serveur est partagée par toutes les sessions du processus, chaque appel d’outil et
chaque `tools/list` remplace donc la valeur du moment de la connexion par le contexte de la session appelante.

Les listes d’outils sont mises en cache par serveur (`FUNCTION_CACHE` dans `src/mcp/server.rs`) jusqu’au redémarrage du serveur ou à l’envoi de
`tools/list_changed`. Une liste que le serveur marque `cacheScope: private` est récupérée une fois par session et supprimée dans
`cleanup_session` ; toute autre liste est récupérée une fois et partagée par toutes les sessions.

| Champ | Valeur |
|-------|-------|
| `role` | Nom du rôle (`developer` pour l’agent `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)` : 16 caractères hexadécimaux hachés à partir du remote git normalisé, ou du chemin canonique à défaut. Une clé stable, pas pour l’affichage |
| `session_id` | ID de session Octomind ; vide hors session |
| `workdir` | Le répertoire d’ancrage de la session (absolu), pas la surcharge `workdir` en cours |
| `git` | Indique si `workdir` est lui-même la racine d’un dépôt git (pas d’un dépôt parent) |
| `shell` | Indique si la session peut appeler l’outil `shell` de ce serveur à cet instant (booléen). `false` quand le filtre d’outils du rôle pour ce serveur laisse `shell` de côté. N’offrez les fonctions qui exécutent des commandes (le paramètre `check` des outils d’édition d’octofs) que s’il vaut `true`. Une ancienne connexion envoie la valeur qu’elle avait à la connexion |
| `context_epoch` | Génération du contexte du modèle de la session (entier non signé, connexions modernes seulement). Elle change chaque fois que le modèle perd des résultats d’outils qu’on lui avait servis : compaction, élagages sur place, réécritures d’historique par `/run`, résultats écartés par une annulation, (ré)initialisation de session. Les valeurs ne se répètent jamais |
| `script` | `true` sur un appel d’outil fait par un script en code mode (connexions modernes seulement). Le modèle ne voit que ce que le script affiche, ne considérez donc pas ce résultat comme vu par le modèle |

Règles pour les auteurs de serveurs :

- Résolvez le contexte à chaque requête et indexez l’état de session par `session_id`. Ne l’appliquez jamais une fois par connexion : la
  requête suivante peut appartenir à une autre session.
- Utilisez `project` quand une clé opaque stable suffit. Pour une clé lisible (`github.com/org/repo`, ou
  `local/<parent>/<dir>` sans remote), dérivez `octolib::utils::path_to_scope(workdir)` ; les deux fonctions lisent le
  même remote git, les deux clés désignent donc toujours le même projet.
- Traitez une absence d’`experimental.session` comme un client sans sessions (Claude Code, autres hôtes) et repliez-vous sur
  la racine propre du serveur.
- Si la liste d’outils dépend de la session (paramètres ou valeurs autorisées différents par session), marquez le résultat
  `tools/list` avec `cacheScope: private`. Une liste publique est montrée à toutes les sessions.
- Si un résultat est donné par rapport à ce que le serveur a renvoyé avant (vues delta d’octofs : « inchangé depuis votre
  dernière vue »), gardez cet état par `session_id` et jetez-le quand `context_epoch` change : le modèle ne le détient peut-être plus.
  Sans `context_epoch` (anciennes connexions, autres hôtes), ne répondez jamais par rapport à un résultat antérieur.

Octobrain (portée de la mémoire d’après `path_to_scope(workdir)`, liste d’outils privée nommant les dépôts de la session), octofs
(répertoire de travail et cache de vues par session) et octocode (le répertoire de chaque session servi comme `mcp --auto`) suivent ces
règles.

### Élicitation

Le `elicitation/create` d’un serveur externe est traité par celui qui répond pour la session ayant fait l’appel d’outil
(`src/mcp/elicitation.rs`). Chaque point d’entrée enregistre ce répondeur avec `set_answerer`, car il diffère selon le
point d’entrée et le client : la CLI interactive enregistre `Answerer::Terminal` (questions posées dans la
zone de saisie par `src/session/chat/elicitation.rs`) ; le serveur WebSocket le fait suivre la propriété de la sortie (`SessionStream::set_owner` dans
`src/websocket/stream.rs`) : `Answerer::Client` tant que la liaison de la connexion propriétaire listait `elicitation_v1`, aucun
sinon, et sans propriétaire vivant les questions ouvertes de la session se terminent ; l’agent ACP enregistre `Client` quand l’`initialize`
du client annonçait `clientCapabilities.elicitation`. Une question `Client` part comme `ServerMessage::Elicitation`
sur le canal de notification de la session (ACP la traduit en son propre `elicitation/create`), attend dans une table en attente et
reçoit sa réponse par `resolve`. `cleanup_session` résout les questions ouvertes d’une session en `cancel` ; les sessions sans
répondeur refusent.

Le routage d’une question vers sa session (`calls_awaiting_elicitation` dans `src/mcp/client.rs`) utilise `IN_FLIGHT_CALLS`, le
registre des tours `tools/call` en cours, indexé par serveur et ID de requête :

- **Les serveurs 2026-07-28** renvoient la question comme un tour `input_required` de l’appel lui-même, elle reçoit donc sa réponse dans la
  tâche et la session de l’appel (`fulfill_input_requests`), entre les tours, sans minuteur de tour en marche.
- **Les serveurs plus anciens en Streamable HTTP** la poussent sur le flux de réponse de son appel ; rmcp l’étiquette avec l’ID
  de requête de cet appel (`InboundStreamOrigin::OutboundRequest`).
- **Les serveurs plus anciens en stdio** ne transmettent aucune association (SEP-2260 ne définit aucun champ sur le réseau) : la question n’est routée que si
  tous les appels en cours sur ce serveur appartiennent à une seule session, sinon elle est refusée.

Un appel fait dans `with_non_interactive` (une tâche MCP détachée) n’interroge jamais personne. Tant qu’une question est ouverte,
le compteur `awaiting_user` de son appel suspend l’échéance d’inactivité et le plafond absolu ; à la fin du tour, son jeton `ended`
retire la question même si le serveur ne l’annule jamais. Les capacités suivent la même règle :
les capacités par requête n’offrent `elicitation` que si la session appelante a un répondeur ; une ancienne poignée de main, qui
parle pour toute la connexion partagée, l’offre quand le processus appelle `accept_elicitations` (CLI interactive,
`octomind server`, `octomind acp`). Aux anciens serveurs, le protocole proposé est 2025-11-25.

## Voir aussi

- [Architecture](02-architecture.fr.md)
- [Compiler depuis les sources](01-building-from-source.fr.md)
- [Outils MCP](../usage/07-mcp-tools.fr.md)
- [Outils locaux](../usage/17-local-tools.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
