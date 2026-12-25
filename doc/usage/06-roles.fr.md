# Rôles et permissions d’outils pour les agents IA

Configurez des rôles pour choisir les prompts système, réglages de modèle et outils d’un agent IA, et vérifier les permissions effectives des
outils. Ce guide s’adresse aux utilisateurs qui créent des rôles locaux ou examinent les permissions effectives d’un agent de tap.

## Comment fonctionnent les rôles

Chaque session tourne avec un rôle. Le rôle détermine :

- **Prompt système** — les instructions pour l’IA
- **Accès aux serveurs MCP** — quels serveurs d’outils sont disponibles
- **Permissions d’outils** — quels outils précis peuvent être utilisés
- **Profil de modèle** — surcharges `[roles.model]` optionnelles, héritées de `[model]`

> **Rôle ou agent de tap.** Un **rôle** est une simple entrée `[[roles]]` de votre configuration, désignée par son nom (par exemple
> `helper`). Un **agent de tap** est un manifeste prêt à l’emploi publié dans un tap (un registre d’agents), désigné par son nom
> (par exemple `developer`). Un nom sans rôle correspondant dans votre configuration est résolu par le registre,
> qui récupère le manifeste et le fusionne par-dessus votre configuration. Un rôle de votre configuration portant le même nom qu’un agent de tap est prioritaire sur l’agent. Le tag d’un agent de tap est `<namespace>` (l’agent de base d’un espace de noms, comme `developer`) ou `<namespace>:<variant>` (une variante d’un tap privé, comme `acme:reviewer` ; une spécialité est une compétence, voir [Compétence ou variante](../integration/04-tap-system.fr.md#compétence-ou-variante)). Voir [Système de taps](../integration/04-tap-system.fr.md) pour les
> détails.

## Rôles livrés et agents de tap

Il est utile de savoir ce qui existe d’origine. La configuration par défaut livre trois rôles simples, et le tap par défaut
(`muvon/tap`, qui correspond au dépôt GitHub `github.com/muvon/octomind-tap`) fournit des agents de tap désignés par leur nom :

| Genre | Identifiant | Ce que c’est |
|------|------------|------------|
| Rôle de configuration | `task_refiner` | Affinage de requête sans référence explicite de serveur |
| Rôle de configuration | `task_researcher` | Aide à la recherche accordant explicitement `view` quand `filesystem` se résout |
| Rôle de configuration | `reduce` | Résumé et réduction sans référence explicite de serveur |
| Agent de tap | `assistant` | La valeur `default` de la configuration ; prompt et outils viennent de son manifeste résolu |
| Agent de tap | `developer` | Exemple d’agent de développement ; prompt et outils viennent de son manifeste résolu |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

Passez le nom exact de l’agent ; les jokers ne fonctionnent pas. Après le démarrage, vérifiez quels outils la session possède :

```text
/role
/mcp list
```

## Définir des rôles personnalisés

Ajoutez cette entrée de rôle complète dans `roles.toml`, à côté du `config.toml` généré. Utilisez `[[roles]]` avec un `name`, pas une
table nommée d’après le rôle. Choisissez un nom simple et unique ; voir [Priorité des rôles](#priorité-des-rôles) pour les collisions.

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### Champs des rôles

`name`, `system` et `welcome` définissent le rôle. `[roles.model]` est optionnelle ; chaque champ qu’elle omet est hérité de
`[model]`.

| Champ | Type | Obligatoire | Description |
|-------|------|----------|-------------|
| `name` | string | oui | Identifiant du rôle |
| `system` | string | oui | Prompt système (accepte les [variables de modèle](../reference/04-environment-variables.fr.md#variables-de-modèle)) |
| `welcome` | string | oui | Message d’accueil au démarrage de la session |
| `model` | table | non | Profil de modèle partiel ; les champs omis sont hérités de `[model]` |
| `mcp` | table | non | Si présente, inclure `server_refs` et `allowed_tools` ; si absente, les deux commencent vides |

`[roles.model]` accepte tous les champs de la table principale `[model]`.

**Priorité de résolution du modèle.** Quand plusieurs sources définissent un modèle, Octomind utilise la première dans cet ordre :

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

Le `[roles.model]` d’un rôle peut remplacer n’importe quel sous-ensemble du profil complet. Les champs manquants sont hérités le long de la chaîne ;
omettre le bloc utilise le profil hérité sans changement. Pour toute la sélection des modèles, voir
[Fournisseurs](04-providers.fr.md).

Pour l’exécution à plusieurs étapes hors session, voir [Workflows](09-workflows.fr.md).

## Permissions d’outils

### Références de serveurs

`server_refs` liste les attributions explicites de serveurs. Par exemple, remplacez la table MCP du rôle `helper` par :

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

Des `server_refs` vides retirent les attributions explicites, mais les serveurs à `auto_bind` exact rejoignent quand même le rôle. Les sessions
CLI interactives reçoivent aussi `schedule` et `monitor` de `orchestration`, même quand le rôle n’a aucune référence de serveur. Cet
ajout interactif n’accorde pas à lui seul `tap`.

Une entrée `server_refs` qui nomme un serveur absent du registre global est **écartée en silence** (elle ne produit qu’un
journal de débogage : `referenced by role but not found in global registry`). Voir la remarque sur `filesystem` ci-dessous.

### Outils autorisés

`allowed_tools` contrôle les outils des serveurs explicitement référencés. Cette autre table n’utilise que des serveurs déclarés
dans le modèle par défaut :

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

Voir [Configuration](03-configuration.fr.md#serveurs-mcp) pour les quatre serveurs intégrés et leurs groupes d’outils.

`filesystem` n’est pas déclaré dans le registre de serveurs par défaut. Fournissez-le par votre configuration MCP externe ou une
capacité de tap avant d’utiliser les exemples ci-dessous. Les noms d’outils appartiennent au schéma de ce serveur externe ; examinez-les avant
de choisir un filtre :

```text
/mcp list
/mcp full
```

**Syntaxe des motifs :**

- `"server:*"` — tous les outils d’un serveur
- `"server:prefix_*"` — correspondance par préfixe au sein d’un serveur (par exemple `filesystem:sh*` correspond à `shell`)
- `"server:tool_name"` — un outil précis
- `"tool_name"` (sans deux-points) — forme rétrocompatible : correspond à ce nom d’outil sur **tous** les serveurs référencés
- Tableau vide `[]` — aucun filtre au niveau du rôle ; le filtre `tools` de chaque serveur enregistré s’applique toujours

Une liste d’autorisation de rôle non vide
sans motif correspondant écarte un serveur explicitement référencé. Un filtre de rôle remplace le filtre `tools` de ce serveur,
`server:*` expose donc tous ses outils même si l’entrée du registre avait un filtre plus étroit.

### Permissions effectives

Un rôle ne se rabat pas sur une liste d’autorisation globale. Quand vous incluez `[roles.mcp]`, précisez les deux champs :

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

Les attributions d’outils ne sont pas un bac à sable du système. Le `monitor` interactif peut exécuter des commandes ; les outils d’exécution et l’activation
automatique de capacités peuvent ajouter des outils. Les exécutables du projet sous `.agents/tools/` sont aussi ajoutés, indépendamment des listes d’autorisation des rôles,
quand la session a des serveurs MCP. Examinez `/mcp list` après une activation ou un changement de rôle.

Pour désactiver l’activation automatique des capacités, modifiez cette clé racine avant tous les en-têtes de table :

```toml
auto_capabilities = false
```

Cela ne retire pas les outils de session interactive ni les outils locaux au projet. Voir [Outils MCP](07-mcp-tools.fr.md) pour la
surface d’outils à l’exécution.

## Serveurs à liaison automatique

Des serveurs MCP peuvent se rattacher automatiquement à certains rôles. Par exemple, enregistrez ceci sous `mcp-core.toml` dans le répertoire de configuration pour
remplacer la définition existante du serveur `core` et la lier au nom exact de l’agent :

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` compare le nom du rôle par chaîne **exacte**.

Le serveur lié est ajouté automatiquement aux `server_refs` du rôle même s’il n’y est pas listé. Un second effet passe facilement inaperçu :

- Pour les références de serveurs nouvellement ajoutées, si le rôle utilise un `allowed_tools` **restreint** (liste non vide), la liaison automatique
  ajoute aussi `"<server>:*"` à `allowed_tools`, pour que les consommateurs en aval restent cohérents avec le serveur ajouté.
- Si `allowed_tools` est **vide** (sans restriction), aucune retouche n’est nécessaire : tout ce que fournit le serveur lié est déjà
  autorisé.

Si une référence explicite a été écartée par le filtre du rôle, la liaison automatique peut rajouter ce serveur. Le filtre `tools` propre au serveur
s’applique toujours à la définition liée automatiquement. Examinez le résultat :

```bash
octomind run developer
```

```text
/mcp list
```

## Exemples de rôles

Ajoutez ces entrées à `roles.toml`. Elles supposent que vous avez enregistré un serveur `filesystem` exposant `view` et
`text_edit` ; utilisez la [mise en place d’un serveur externe](03-configuration.fr.md#serveurs-mcp) avec ce nom de serveur et votre
exécutable installé. Elles montrent des attributions de serveurs, pas un bac à sable complet.

### Accès développeur complet

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### Analyste avec accès en lecture

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### Rédacteur de documentation

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## Utiliser des rôles personnalisés

Après avoir ajouté les exemples et configuré le serveur filesystem, démarrez chacun par son nom local :

```bash
octomind run developer
octomind run analyst
octomind run docs
```

L’exemple `docs` exige un identifiant OpenAI. La configuration livrée ne contient aucun rôle simple `developer` ; l’exemple
ci-dessus le crée, et un rôle local l’emporte sur un agent de tap de même nom. Sans ce rôle, `octomind run developer`
démarre l’agent de tap `developer`.

### Changer de rôle en cours de session

Ces noms nus désignent explicitement les entrées locales `[[roles]]` des exemples ci-dessus :

```text
/role
/role analyst
```

Un changement `/role` réussi reconstruit le prompt système, réinitialise MCP, applique le profil de modèle résolu du nouveau
rôle et enregistre le rôle dans la session. La configuration globale reste inchangée. L’application du profil peut remplacer
un choix `/model` ou `/effort` antérieur ; réappliquez ces commandes après le changement si nécessaire.

### Priorité des rôles

Deux cas distincts, à ne pas confondre :

1. **Collision de nom entre manifeste et configuration.** Quand un manifeste de tap contient une entrée `[[roles]]` dont le `name` double un
  rôle déjà défini dans votre configuration de base, **le rôle de base (configuration) l’emporte** et le rôle de même nom du manifeste est
  ignoré (la fusion du manifeste dédoublonne par nom, la base gagne).
2. **Un rôle local de même nom qu’un agent de tap est prioritaire.** `octomind run developer` démarre alors votre rôle local
  `developer`, pas l’agent de tap. Utilisez un nom qu’aucun agent de tap ne porte quand vous voulez les deux.

> **Les noms de rôles simples inconnus sont refusés.** Les noms nus fournis par l’utilisateur sont validés avant la mise en place de la session ou le
> changement `/role`, sauf si le nom est un agent de tap comme `developer` (un rôle local
> de même nom l’emporte). Un tag avec `:` qu’aucun tap ne possède échoue avec une erreur qui liste les variantes de son espace de noms, ou indique qu’aucun tap installé ne l’a. Écrivez exactement les noms de rôles locaux.

## Dépannage

**Pourquoi un outil manque-t-il ?** Vérifiez que son serveur est enregistré, référencé ou lié automatiquement, et couvert par la liste d’autorisation.
Examinez ensuite l’état de la connexion et les schémas :

```text
/mcp health
/mcp full
```

**Pourquoi des outils sont-ils présents avec des `server_refs` vides ?** Vérifiez la liaison automatique, l’ajout interactif de `schedule`/`monitor`,
les capacités automatiques et les outils locaux au projet. Des attributions explicites vides ne décrivent pas tout l’environnement d’exécution.

**Pourquoi la modification d’un rôle efface-t-elle d’anciens réglages ?** Quand plusieurs fichiers de configuration définissent un rôle de même nom, la dernière
entrée remplace entièrement les précédentes. Répétez ses champs obligatoires. Les manifestes de tap fonctionnent à l’inverse : un rôle ou un
serveur MCP que votre configuration a déjà sous le même nom est conservé. Validez après modification :

```bash
octomind config --validate
```

## Voir aussi

- [Configuration](03-configuration.fr.md)
- [Fournisseurs d’IA](04-providers.fr.md)
- [Sessions](05-sessions.fr.md)
- [Outils MCP](07-mcp-tools.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
