# Commandes personnalisées, agents et modèles de prompts

Ajoutez à Octomind des commandes personnalisées, des sous-agents ACP et des modèles de prompts : définissez-les dans un fichier TOML de votre répertoire de configuration.

## Pour commencer

La commande `reduce` livrée compresse l’historique de la conversation par le rôle local `reduce`. Dans une session existante :

```text
/run
/run reduce
```

Sous Unix, vous pouvez [recharger la configuration](03-configuration.fr.md#reload-a-running-process-unix) pour charger des commandes visant
des rôles existants. Si le changement ajoute une entrée `[[roles]]`, comme `analysis` ci-dessous, le rechargement entier est refusé ; redémarrez
plutôt Octomind. Un nouveau lancement ressemble à ceci :

```bash
octomind run assistant
```

Voir la [référence de configuration](../reference/03-config-reference.fr.md) pour les emplacements et les règles de chargement.

## Types d’extensions

- **Commandes** — étapes adossées à ACP, déclenchées de façon interactive avec `/run <name>` (`[[commands]]`).
- **Agents** — rôles de tap installés ou privés à la session, auxquels on délègue par `orchestration:tap`.
- **Prompts** — modèles de prompts réutilisables mis en file avec `/prompt <name>` (`[[prompts]]`).

Tous sont définis par l’utilisateur (ou fournis par un tap). La configuration par défaut livre une commande (`reduce`) et un agent
(`context_gatherer`).

## Commandes personnalisées

Les commandes se lancent avec `/run <name> [input]` et s’exécutent par ACP (Agent Client Protocol). Le modèle, le prompt système et l’accès aux outils
MCP vivent dans la configuration `[[roles]]` ; les commandes référencent les rôles par le champ `command`.

Une commande écrite `octomind acp <role>` tourne dans le processus de la session, rien n’est donc lancé pour elle. Tout
autre programme est lancé comme processus enfant et doit parler ACP sur stdio. Les cas où `octomind acp` obtient tout de même un
processus à part sont listés sous [Délégation d’agents](../integration/02-acp-protocol.fr.md#agent-delegation).

### Configuration

L’exemple ci-dessous est une commande personnalisée illustrative : elle n’est pas livrée par défaut et exige un rôle `analysis`
correspondant dans `[[roles]]` (voir l’exemple de rôle plus bas) :

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`, `output_mode` et `output_role` sont **tous obligatoires** : ils n’ont pas de valeur par défaut serde, omettre l’un
d’eux est donc une erreur d’analyse TOML. Seul `workdir` a une valeur par défaut (`"."`).

### Modes d’entrée

Comment la commande reçoit la conversation en entrée :

| Mode | Description |
|------|-------------|
| `"last"` | Entrée explicite plus la dernière réponse de l’assistant ; avec une entrée vide, la dernière réponse de l’assistant ou la dernière vraie tâche de l’utilisateur |
| `"all"` | Transcription chronologique sans messages système, suivie de la tâche en cours |
| `"summary"` | Texte de l’assistant concaténé et tronqué à 2000 caractères, plus l’entrée en cours et une demande de résumé |

### Modes de sortie

Comment la sortie de la commande affecte la session :

| Mode | Description |
|------|-------------|
| `"none"` | Traitement intermédiaire, ne modifie pas la session |
| `"append"` | Ajoute la sortie comme nouveau message à la session |
| `"replace"` | Garde le premier message système, reconstruit l’accueil et les instructions, et insère toutes les sorties de la commande |
| `"last"` | Ajoute seulement la dernière réponse à la session (ignore les sorties multiples) |
| `"restart"` | Efface tous les messages et n’insère que la dernière sortie de la commande |

### Champs des commandes

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `name` | string | oui | Nom de la commande, tapé après `/run` |
| `description` | string | oui | But lisible (affiché dans l’aide) |
| `command` | string | oui | Commande ACP à exécuter : `octomind acp <role_name>` |
| `workdir` | string | non | Répertoire de travail (le seul champ avec une valeur par défaut : `"."`). Les chemins relatifs se résolvent depuis le répertoire de travail de la session. |
| `input_mode` | string | oui | `"last"`, `"all"` ou `"summary"` |
| `output_mode` | string | oui | `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | oui | `"assistant"` ou `"user"` — rôle des messages de sortie. Pas de valeur par défaut ; à définir explicitement. |

Le champ `command` est découpé aux espaces en un exécutable et des arguments ; il n’est pas évalué par un shell. N’y
mettez ni guillemets de shell, ni pipes, ni affectations d’environnement. Pour une logique de lancement complexe, pointez `command` vers un exécutable enveloppe qui démarre le serveur ACP. Le modèle, le
prompt système et l’accès aux outils sont résolus par le rôle enfant ACP.

Exemple de définition de rôle (dans la configuration ou venant de taps) que viserait la commande `analysis` ci-dessus :
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### Utilisation

```text
/run
/run analysis Check the assumptions in this design
```

`/run` résout les commandes par `Config::get_role_config` ; la fusion actuelle de la configuration fournit aux rôles l’ensemble global
`[[commands]]`. Le parent utilise l’ensemble de commandes résolu du rôle courant ; l’exécutable de `command` sélectionne le rôle enfant.
Les mots ajoutés après le nom de la commande deviennent son entrée explicite. Sans eux, `/run` fournit la dernière vraie tâche de
l’utilisateur. Les contrôles de dépense de session et de requête peuvent refuser l’exécution avant le démarrage de l’enfant.

## Agents

Voir [Déléguer du travail à des rôles de tap](../use-cases/05-multi-agent-delegation.fr.md) pour créer, lancer et enregistrer un spécialiste.

## Modèles de prompts

Des prompts réutilisables envoyés dans la session par `/prompt <name>`. Le texte du prompt est mis dans la boîte de réception de la session et repris
par la boucle principale comme un **message utilisateur** normal au tour suivant : l’IA y répond donc comme à un nouveau tour utilisateur, il n’est pas
ajouté en silence. Le modèle est envoyé tel quel : la substitution de variables de modèle de prompt (`{role}`, `{model}`, etc.)
n’est pas implémentée aujourd’hui.

Le champ `description` est optionnel ; les exemples ci-dessous le définissent, mais il peut être omis.

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### Utilisation

```text
/prompt
/prompt review
```

## Questions fréquentes

**Pourquoi ma commande manque-t-elle dans `/run` ?** Placez-la dans `[[commands]]`. Si son rôle cible existe déjà, rechargez la
configuration sous Unix ou redémarrez Octomind. Si vous avez aussi ajouté une entrée `[[roles]]`, le rechargement entier est refusé ;
redémarrez plutôt. Invoquez ensuite `/run` de nouveau pour lister les commandes chargées.

**Pourquoi une commande ne démarre-t-elle pas ?** Vérifiez que son exécutable est installé et que son rôle se résout. Définir une commande ne définit pas un rôle.

```bash
octomind acp analysis --help
```

Ceci vérifie la syntaxe de la ligne de commande ; cela ne lance ni ne valide le rôle personnalisé. Démarrez une session et invoquez la
commande avec une petite entrée pour vérifier l’exécution :

```text
/run analysis Summarize the assumptions in the previous answer
```

**Pourquoi replace a-t-il supprimé ma conversation ?** `output_mode = "replace"` garde le premier message système, reconstruit
l’accueil et les instructions et remplace l’ancienne conversation par les sorties de la commande. Utilisez `append` pour conserver la
conversation.

## Références dans le code source

- [Définitions livrées](../../config-templates/default.toml)
- [Champs des commandes et préparation de l’entrée](../../src/session/layers/layer_trait.rs)
- [Modes de sortie des commandes](../../src/session/chat/command_executor.rs)
- [Exécution des agents](../../src/acp/driver.rs)
- [Mise en file des prompts](../../src/session/chat/session/commands/prompt.rs)

## Voir aussi

- [Outils MCP](07-mcp-tools.fr.md)
- [Compression du contexte](08-compression.fr.md)
- [Workflows](09-workflows.fr.md)
- [Rôles](06-roles.fr.md)
- [Intégration aux éditeurs](12-editor-integration.fr.md)
