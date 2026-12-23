# Système de taps : partager et installer des agents IA réutilisables

Installez et créez des agents, compétences, capacités, workflows et plugins Octomind réutilisables avec les taps, des paquets d’agents partageables. Ce guide couvre la gestion des taps, la configuration des manifestes et le comportement du cache qu’il faut connaître quand on développe un tap.

## Gérer les taps

### Lister les taps

```bash
octomind tap
```

### Ajouter un tap

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

Le répertoire local doit déjà exister. Utilisez `./` ou un chemin absolu pour que la cible du lien symbolique se résolve correctement.

### Retirer un tap

```bash
octomind untap myorg/my-agents
```

Retirer un tap local supprime son enregistrement et son lien symbolique et préserve le répertoire source. Retirer un tap GitHub laisse
son clone sur le disque. Aucune des deux opérations ne vide le cache distinct des manifestes d’agents.

### Créer un nouveau tap

```bash
octomind tap init myorg/my-agents --agent my-agents
```

Amorce un tap prêt à l’emploi à partir du squelette du tap par défaut (`scaffolds/tap/` dans le tap intégré téléchargé en local).
En une commande, il :

1. Génère le squelette dans `./octomind-my-agents/` (remplaçable avec `--dir`), en remplaçant les espaces réservés `__TOKEN__` (comme `__AGENT_NAME__`, le nom de l’agent de départ) dans
  les chemins et les contenus des fichiers. La génération échoue si un marqueur reste non résolu et refuse une destination non vide.

2. Lance la commande optionnelle configurée par `[post_create] validate` dans `scaffold.toml`, avec `sh -c`.
3. Initialise un dépôt Git.
4. Enregistre le répertoire comme tap local.

`--agent` nomme l’agent de départ et vaut par défaut le nom du dépôt. Le nom est fait de minuscules, chiffres et traits d’union,
commence par une lettre et ne contient donc pas de `:`. L’agent de départ est écrit dans `agents/<name>/default.toml` et son tag est `<name>`.
Démarrez-le avec ce nom :

```bash
octomind run my-agents
```

Pour choisir ensemble le répertoire de sortie et l’agent de départ :

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

Utilisez un ID de tap sous votre propre compte GitHub quand vous publiez. L’installation distante attend un dépôt nommé
`octomind-<repo>` ; pour `myorg/my-agents`, c’est `myorg/octomind-my-agents`.

### Tap intégré

Le tap par défaut `muvon/tap` est toujours présent comme **repli de dernière priorité**. Il est cloné automatiquement à la première utilisation, et on
ne peut ni l’ajouter (`tap muvon/tap` est refusé) ni le retirer (`untap muvon/tap` est refusé).

La section `[registry]` de votre configuration le nomme ainsi que la révision à servir :

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

Les deux clés viennent de votre configuration ; Octomind n’a pas de repli intégré pour elles. La mise à niveau de la configuration les écrit à partir du modèle. Les taps ajoutés avec `octomind tap` suivent leur branche par défaut.

## Priorité des taps

À la recherche d’un manifeste hors cache, la priorité est :

1. Les taps ajoutés par l’utilisateur (dans l’ordre d’ajout)
2. Le tap intégré par défaut (`muvon/tap`)

Quand plusieurs taps fournissent le même nom d’agent, le **premier listé l’emporte** et une ligne de journal de niveau debug est
émise (`'…' found in multiple taps — using first match`). Les compétences suivent aussi la règle du premier trouvé. Les références de
capacités nues dans les manifestes essaient d’abord le tap de l’agent ; les références épinglées et les surcharges de fournisseur restreignent davantage
la recherche de capacités, comme décrit plus bas.

## Disposition d’un tap

Un tap est un dépôt Git (ou un répertoire local) contenant :

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

Chaque répertoire sous `agents/` est un **espace de noms**. Son `default.toml` est l’**agent de base** de l’espace de noms, avec le
tag `<namespace>`. Chaque autre `<variant>.toml` est une **variante**, avec le tag `<namespace>:<variant>`. Le tag
`<namespace>:default` est l’agent de base, et sa forme canonique est `<namespace>`. Un espace de noms peut contenir des variantes et aucun
`default.toml`. Une compétence sous `agents/<namespace>/skills/` appartient à cet espace de noms. Voir [Compétences](#compétences).

> Deux fichiers distincts interviennent quand vous travaillez avec les taps : le **dépôt de tap sur le disque** (l’arbre ci-dessus : `agents/`,
> `deps/`, `capabilities/`, `workflows/` et `plugins/`) et **votre `config.toml`** (où vivent `[taps]`,
> `[capabilities]` et `[registry]`). Chaque extrait TOML ci-dessous indique à quel fichier il appartient.

## Manifestes d’agents

Les manifestes d’agents sont des fichiers TOML à `agents/<namespace>/default.toml` (l’agent de base) et
`agents/<namespace>/<variant>.toml` (une variante). Un espace de noms et une variante sont chacun en minuscules, chiffres et
traits d’union, et commencent par une lettre. Un lien symbolique sous `agents/<namespace>/` n’est pas listé comme agent, mais un lien pointant vers un manifeste du même
répertoire par son simple nom de fichier (`chief.toml -> default.toml`) est un **alias** : un tap fait ainsi fonctionner un ancien
nom d’agent. `<namespace>:chief` démarre alors l’agent derrière le lien, une session enregistrée sous l’ancien nom reprend avec cet
agent, et le journal au niveau info dit `` `<tag>` is an alias of `<target>`; using `<target>` ``. La complétion des tags et les listes
d’agents omettent l’alias. Un lien qui pointe hors de son répertoire n’est pas un alias, et un vrai manifeste du même
nom est un agent à part entière, jamais redirigé. Un fichier `agents/<name>.toml` directement sous `agents/`
est une erreur qui nomme le chemin que le fichier doit avoir, `agents/<name>/default.toml`. Une variante est un manifeste complet à
elle ; elle n’hérite de rien de l’agent de base. Pour la découverte, les commentaires d’en-tête `# Title:` et `# Description:`
sont obligatoires et alimentent l’appariement d’agents de l’outil `tap` (ils forment le corpus d’embeddings). Ils ne sont
**pas** utilisés par la complétion shell de `octomind run`, qui tire le tag du seul nom de fichier :

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

Le `name` du rôle est **toujours injecté d’office à partir du tag** : le nom de l’agent est écrit dans le `name` de la première entrée
`[[roles]]`, en écrasant toute valeur que vous y déclarez. Déclarez `name` pour la lisibilité, en tenant le tag tiré du nom de fichier
pour faisant foi. Les manifestes peuvent inclure toute section de configuration : rôles, commandes, serveurs MCP, etc.

`octomind run <tag>` démarre cet agent. `octomind run developer` démarre `agents/developer/default.toml` et `octomind run acme:reviewer` démarre `agents/acme/reviewer.toml` d’un tap privé. Une variante inconnue est une erreur qui liste les agents de l’espace de noms. Une spécialité d’un agent est une compétence, et une variante est l’exception ; voir [Compétence ou variante](#compétence-ou-variante).

Si le rôle a besoin d’outils pour gérer sa configuration (`mcp` / `skill` / `capability`), incluez `"runtime"` dans
`server_refs`. Incluez `"orchestration"` pour `tap`, `schedule` ou `monitor`. La planification est faite par un plugin, pas par un outil, et
`core` n’est nécessaire que pour le `recall` conditionnel quand l’attention ou la gouvernance de compression est activée.

## Compétence ou variante

Un agent couvre tout un domaine de travail et fait le travail lui-même. Une spécialité à l’intérieur du domaine (une procédure, un format, une
juridiction, une plateforme) est une compétence de l’espace de noms de l’agent. C’est le cas par défaut, et c’est ainsi qu’est construit le tap communautaire
`muvon/tap` : 34 agents de base, des centaines de compétences rattachées à un espace de noms, aucune variante.

Une variante (`<namespace>:<variant>`) est l’exception. Elle est réservée à un tap privé, et seulement quand une compétence ne peut pas faire le travail.
Choisissez en posant ces questions, dans l’ordre :

1. L’agent a-t-il besoin d’instructions en plus pour une procédure, un format, une juridiction ou une plateforme ? Écrivez une compétence.
2. A-t-il besoin d’outils en plus de ceux de l’agent de base ? Écrivez une compétence qui les apporte avec `capabilities:` dans son
   frontmatter.
3. A-t-il besoin de son propre prompt système et de sa propre identité, de son propre ensemble de capacités (moins d’outils ou d’autres), de son propre
   modèle ou de ses propres règles de sécurité ? Écrivez une variante.

Une variante est un manifeste complet à elle, chaque élément repris de l’agent de base doit donc être tenu à jour à la main.

## Compétences

Chaque compétence de tap vit à `agents/<namespace>/skills/<skill>/SKILL.md`. Son espace de noms propriétaire vient de ce chemin
et comprend l’agent de base et toutes les variantes. Octomind ignore l’ancien répertoire `skills/` de premier niveau des taps
et tout `domains:` dans le frontmatter d’une compétence de tap. Déplacez chaque ancienne compétence sous l’espace de noms propriétaire et retirez ce
champ ; la barrière `domains` des capacités, distincte, est inchangée.

Les règles, les étapes de workflow, `OCTOMIND_SKILLS` et les chargements par nom seul ne peuvent activer les compétences de tap que dans leur espace de noms propriétaire.
Les listes manuelles incluent tous les espaces de noms des taps installés. Utilisez `/skill <namespace>/<name>` ou l’outil `skill` avec la
même référence pour emprunter des instructions d’un autre espace de noms sans activer de capacités ni de validateurs.
Lancez le spécialiste ou déléguez-lui pour un travail qui a besoin de ses outils. Voir [Compétences](../usage/15-skills.fr.md).

Les compétences ne sont **pas réservées aux taps**. Elles sont résolues (le premier trouvé l’emporte, dédoublonnées par nom) depuis, dans l’ordre : les taps, puis
`<workdir>/.agents/skills/`, puis `~/.agents/skills/`. Les compétences des Agent Plugins sont cherchées ensuite, suivies des compétences
que génère un plugin comme Besydr. Les sources ultérieures ne peuvent pas masquer une compétence rédigée déjà trouvée par son nom.
La règle de propriété des taps ne change pas ces sources. Les [compétences par MCP](../usage/07-mcp-tools.fr.md#skill--gestion-des-compétences-des-taps)
sont un mécanisme distinct : l’outil `skill` les charge depuis les serveurs connectés, pas depuis les répertoires de taps.

Une compétence peut déclarer `capabilities: [...]` dans son frontmatter. Une activation complète charge leurs serveurs ; un chargement
manuel d’un autre espace de noms ne le fait pas. Oublier une compétence libère les références de serveurs qu’elle détient ; l’ancien contenu injecté est
nettoyé à la compression suivante.

### Structure d’une compétence

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### Utiliser des compétences en session

Les appels MCP `skill` utilisent ces arguments JSON. Listez d’abord les compétences, puis utilisez un nom installé exact (ici `code-review`) :

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

Pour les instructions de rédaction et des exemples complets de `SKILL.md`, voir [Compétences](../usage/15-skills.fr.md).

À l’activation, les instructions de la compétence et un catalogue des ressources (scripts, références et fichiers) sont injectés dans
le contexte ; les chemins des ressources sont absolus.

## Espaces réservés du manifeste

Les espaces réservés INPUT et ENV se résolvent pendant le [pipeline de résolution](#depuis-la-cli), avant les scripts de dépendances et l’initialisation
MCP. CWD se résout plus tard, au rendu des prompts. Échappez tout littéral que vous ne voulez pas voir remplacé en doublant
les accolades (`{{{{INPUT:KEY}}}}`).

- **`{{INPUT:KEY}}`** : un stock de valeurs persistant. Demandé à l’utilisateur **une fois**, puis enregistré dans `inputs.toml` sous la
  racine des données et réutilisé à chaque exécution suivante. Utilisez-le pour les identifiants à saisir une seule fois. (La portée du résolveur
  non interactif échoue sur les valeurs manquantes. Une exécution de tap servie dans le processus de la session est dans cette portée ; un processus
  `octomind acp` démarré seul ne l’est pas. Remplissez les entrées avant de lancer sans surveillance.)

- **`{{ENV:KEY}}`** : une variable d’environnement. Si `KEY` est définie, même à une chaîne vide, elle est utilisée telle quelle ; sinon
  l’utilisateur est interrogé et la valeur est ajoutée à `./.env` dans le répertoire courant (chargé automatiquement la fois suivante) et
  définie dans le processus courant.

- **`{{CWD}}`** : le répertoire de travail courant à l’exécution (résolu par la couche des espaces réservés de prompts, par exemple dans le prompt
  `system` d’un rôle).

Quand un agent appelle `tap(action="run", prompt=…)`, le moteur choisit l’agent cible parmi ceux que l’appelant peut joindre :

- Un agent de base avec la capacité `orchestration` atteint les variantes de son propre espace de noms, sans en-tête.
- L’en-tête `# Uses:` d’un agent de base ajoute des agents : une liste séparée par des virgules dont les entrées sont `<namespace>`,
  `<namespace>:<variant>` ou `*` pour tous les autres agents, variantes comprises. Un agent avec cet en-tête déclare la
  capacité `orchestration`. Une entrée vide, le nom de l’agent lui-même ou un agent inexistant est une erreur au
  chargement de l’agent.
- Une variante n’a pas d’en-tête `# Uses:` (le moteur n’en lit pas) et n’atteint que des copies d’elle-même.
- Un appelant qui n’est pas un agent de tap, comme un rôle de votre configuration locale, atteint tous les agents installés.

```toml
# agents/assistant/default.toml
# Uses: *
```

Dans le tap communautaire, `assistant` est le seul agent avec `# Uses: *` ; les autres agents avec `orchestration` listent les agents qui reprennent une partie de leur propre travail. Depuis le checkout du tap, lancez `grep -H '^# Uses:' agents/*/default.toml` pour voir les passages de relais actuels. Un agent qui n’atteint aucun autre agent peut tout de même démarrer des copies de lui-même avec `tap` (voir [Depuis une session](#depuis-une-session--loutil-dorchestration-tap)).

Par exemple, utilisez dans un manifeste un libellé de projet stocké et une URL de service fournie par l’environnement :

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

Lancez-le une fois en interactif pour répondre à `PROJECT_LABEL` ; un `.env` existant est chargé au démarrage de la CLI et remplace les valeurs
d’environnement du processus, gardez donc son `SERVICE_URL` cohérent avec la valeur voulue :

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## Dépendances (`[deps]`)

Les manifestes d’agents (et les fichiers de fournisseurs de capacités) déclarent les dépendances d’outils externes sous `[deps] require` :

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

Chaque entrée est une chaîne `org/tool` qui correspond à un script à `<tap_root>/deps/<org>/<tool>.sh` (par exemple `local/git` →
`deps/local/git.sh`). Les noms plats ne sont pas refusés par la syntaxe ; ils se résolvent directement en `deps/<name>.sh` et ne fonctionnent que
si ce fichier existe. Les scripts :

- Tournent dans l’ordre, via `bash`, **à chaque résolution** d’un tag d’agent (pas seulement à la première exécution) : ils doivent être
  **idempotents** : sortir `0` immédiatement si l’outil est déjà installé, non nul pour abandonner.
- Tournent **après** la résolution des espaces réservés `{{INPUT}}`/`{{ENV}}` et **avant** l’initialisation MCP.
- Contrat d’exécution : stdin est nul, stdout est supprimé (réservé à Octomind), stderr est capturé et rapporté dans
  le message d’erreur en cas d’échec ; sortie `0` = ok, non nulle = abandon avec une erreur.

Un script de vérification de dépendance à `deps/local/git.sh` peut échouer clairement quand son prérequis manque :

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## Capacités

Une capacité découvrable à l’exécution exige des métadonnées plus au moins un fichier de fournisseur :

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml` porte les métadonnées communes à tous les fichiers de fournisseurs :

| Clé | Exigence | Comportement |
|-----|-------------|----------|
| `triggers` | Tableau non vide | Expressions utilisées pour l’activation sémantique automatique ; le chargement à l’exécution refuse des déclencheurs absents ou vides. |
| `domains` | Tableau optionnel d’espaces de noms ; vide signifie universel | L’activation à l’exécution exige que l’espace de noms de l’agent en cours soit listé, comme `developer` pour `developer` et `developer:acme`. |

La barrière de domaine s’applique à l’activation automatique à l’exécution, à `capability list`/`discover`/`enable` et à
`OCTOMIND_CAPABILITIES`. L’expansion statique de `capabilities = [...]` dans un manifeste d’agent lit directement le câblage des fournisseurs
et n’applique pas cette barrière. Chaque fichier de fournisseur porte `[deps]`, les références et filtres d’outils
de `[roles.mcp]` et, en option, des définitions `[[mcp.servers]]`.

Pour `capabilities/git-tools/config.toml` :

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

Enregistrez les fichiers de capacité sous le tap `octomind-my-agents` créé plus tôt, et gardez le script `deps/local/git.sh`
de l’exemple de dépendance. Ces clés de métadonnées sont analysées par le registre, pas comme configuration Octomind de premier niveau.
Créez le fournisseur par défaut :

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

C’est une capacité faite seulement de dépendances : l’activer vérifie que Git est installé et n’expose aucun outil MCP en plus.
Un fournisseur peut aussi lier un serveur configuré existant pour l’expansion statique du manifeste :

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

`[roles.mcp]` est ici un fragment de fournisseur consommé par l’expansion du manifeste, pas une déclaration de rôle. Dans un manifeste d’agent,
gardez `[[roles]]` avec un `name` explicite. L’activation d’une capacité à l’exécution exige un câblage `[[mcp.servers]]` concret ou des
dépendances à installer ; un fragment ne contenant que des références sert à l’expansion statique du manifeste.

### Référencer des capacités

Les références de capacités (`capabilities = [...]` dans un manifeste d’agent, `capabilities: [...]` dans le frontmatter d’une compétence,
`capability(action="enable", name="git-tools")` et `OCTOMIND_CAPABILITIES`) acceptent les trois mêmes formes :

- `git-tools` : cherchée dans les taps dans l’ordre, le premier résultat gagne (un manifeste d’agent essaie d’abord son propre tap).
- `octomind/git-tools` : cherche seulement dans le tap de base intégré ; échoue s’il ne livre pas cette capacité.
- `myorg/git-tools` : épinglée au premier tap connecté dont le propriétaire est `myorg`.

L’épinglage compte quand un tap tiers livre une capacité sous le même nom qu’une capacité de base : une référence nue
se résout vers le tap listé en premier. Les scripts `[deps]` d’une capacité épinglée tournent contre son propre tap, pas celui de
l’agent qui la référence. Les surcharges de fournisseur (ci-dessous) et le registre des capacités actives sont indexés par le nom nu,
`myorg/git-tools` et `git-tools` sont donc la même capacité une fois chargées.

Par exemple, remplacez le `agents/developer/default.toml` précédent de votre tap local par ce manifeste. Placez les références de
capacités au premier niveau, avant tout en-tête de table :

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

Pour l’activation à l’exécution, listez d’abord les capacités disponibles et choisissez un nom exact :

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

Pour la demander au démarrage pour un rôle du domaine developer :

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### Surcharges de fournisseur

Pour choisir un autre fournisseur, créez d’abord son fichier. Cet exemple utilise la même vérification de dépendance :

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

Sélectionnez ensuite ce fournisseur dans `config/config.toml` :

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

Cela sélectionne `capabilities/git-tools/local.toml` dans le tap. Sans surcharge, le nom de fichier est `default.toml`.

## Surcharges de modèle

Définissez dans votre configuration un modèle préféré pour des agents de tap précis :

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

Une clé est un tag ou un espace de noms. `"acme:reviewer"` s’applique à cette variante ; `"acme"` s’applique à l’agent de base et à
toute variante sans clé propre, et un tag exact l’emporte sur son espace de noms. Une clé écrite sous un alias de l’agent s’applique après le tag exact et
avant l’espace de noms.

Cela ne remplace que le nom du modèle principal pour `octomind run my-agents` ; les autres paramètres héritent de `[model]` sauf si
le rôle les remplace. Les champs explicites à l’exécution l’emportent, puis le profil de rôle du manifeste, puis la correspondance de nom du tap, puis
`[model]`.

## Utiliser les agents de tap

### Depuis la CLI

Lancez un agent de tap par son nom :

```bash
octomind run my-agents
```

Cela utilise l’agent de départ créé ci-dessus. Découvrez les tags installés sur votre machine avec :

```bash
octomind complete run
```

`octomind run` sans argument démarre le `default` de la configuration, qui est `assistant`. Si votre configuration définit un rôle du même nom qu’un agent de tap, ce rôle a priorité sur l’agent de tap. Il en va de même pour `octomind acp` et la commande `/role`. Le paramètre `role` de `tap(action="run")` choisit un rôle de tap installé ou privé à la session, jamais un rôle de configuration locale. Un tag avec `:` qu’aucun tap ne possède est une erreur : elle liste les agents de l’espace de noms, ou dit que le tag n’est dans aucun tap installé.

Pour définir un spécialiste privé à la session, appelez `tap(action="create")`, puis lancez le tag de rôle renvoyé. Le spécialiste n’a aucun outil sauf accord explicite. `tap(action="persist")` l’enregistre dans le tap personnel sans invite d’approbation, et `tap(action="unpersist")` le supprime ; voir l’[exemple de délégation](../use-cases/05-multi-agent-delegation.fr.md).

Pour démarrer un agent dans une session en lecture seule (les scripts configurés par l’utilisateur, comme les hooks de garde-fous, tournent toujours ; `/run` et `/workflow` sont refusés), ajoutez `--readonly` ; voir [Sessions en lecture seule](../usage/05-sessions.fr.md#sessions-en-lecture-seule).

Quand un nom se résout vers un agent de tap, Octomind exécute le pipeline de résolution complet :

1. **Récupère** le manifeste d’agent correspondant dans les taps (le premier trouvé gagne ; mis en cache en local, voir [Cache des
  manifestes](#cache-des-manifestes))

2. **Développe les capacités** : toute `capabilities = [...]` déclarée dans le manifeste est résolue et fusionnée (voir
  [Référencer des capacités](#référencer-des-capacités)). Une capacité dont le câblage référence un `{{ENV:KEY}}` non défini ou vide
  est ignorée avec ses dépendances et serveurs, la même barrière qu’applique l’activation automatique, l’agent démarre donc
  sans cet outil au lieu de demander sa clé.

3. **Résout les espaces réservés** : `{{INPUT:KEY}}` (demandé une fois, mis en cache) et `{{ENV:KEY}}` (valeur d’environnement, y compris une
  chaîne explicitement vide, ou repli dans `.env` après demande) sont remplacés (voir [Espaces réservés
  du manifeste](#espaces-réservés-du-manifeste))

4. **Lance les scripts de dépendances** : tout script `[deps] require = [...]` tourne avant l’initialisation MCP (voir
  [Dépendances](#dépendances-deps))

5. **Injecte le tag** comme nom de rôle (le nom de l’agent devient le `name` du rôle)
6. **Fusionne** le manifeste dans la configuration et démarre la session

Si un manifeste a besoin d’une valeur manquante, la résolution peut la demander sur stderr avant le démarrage de la session. Fournissez les identifiants
avant d’automatiser des agents ACP et des exécutions de tap ; ne comptez pas sur leur stdin pour une saisie interactive d’identifiants.

### Depuis une session : l’outil d’orchestration `tap`

Dans une session en cours, le modèle peut confier une tâche à un autre agent avec l’outil `tap` du serveur intégré `orchestration`.
Le moteur apparie le prompt à un agent. Le modèle peut aussi en nommer un avec `role`, un nom d’agent. Un agent peut démarrer ainsi des copies de lui-même (`role` à son propre nom, ou sans `role` quand il n’atteint aucun autre agent), et `readonly: true` démarre une copie en lecture seule.

L’agent démarré sait qu’il rend compte à un autre agent, car octomind ajoute une section `<delegated_run>` à son prompt
système. Personne ne peut lui répondre en cours de route, il ne pose donc pas de question : il prend la lecture la plus raisonnable de la demande, termine
et énonce ses hypothèses. Une étape réservée à un oui explicite de l’utilisateur (supprimer, déployer, envoyer, publier, payer) reste
non faite sauf si la demande nomme exactement cette étape, et le message final le signale. Le message final commence par le
résultat. Une demande porte donc la tâche, les preuves et les critères d’acceptation, sans lignes « ne demande pas » ni
« renvoie le résultat complet ». Les exécutions en pipe et JSONL, étapes de workflow comprises, reçoivent les mêmes règles dans une
section `<autonomy>`.

Voici des objets d’arguments JSON pour des appels MCP séparés :

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

Remplacez l’ID illustratif ci-dessous par l’`id` réel renvoyé par `run` :

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

Après l’arrêt ou la fin d’une exécution, reprenez-la dans la même session parente :

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` remplace en option le modèle de l’enfant sans changer de rôle. Omis, une nouvelle exécution utilise le modèle configuré et une reprise garde son modèle enregistré.

`effort` remplace en option le niveau de raisonnement de l’enfant (`none`, `low`, `medium`, `high`, `xhigh` ou `max`). Omis, une nouvelle exécution utilise le niveau configuré du rôle et une reprise garde le niveau de départ.

`workdir` vaut par défaut le répertoire de la session parente. La reprise réutilise le rôle et le répertoire d’origine et refuse un
job déjà en cours. Les jobs sont suivis dans la session parente, `list` est donc une liste d’exécutions, pas le catalogue des rôles installés.

Pour activer dans la session courante des capacités correspondant à une intention, utilisez l’action supplémentaire `capability` :

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

Chaque `run` renvoie un id d’exécution de la forme `tap-<role-with-dashes>-<word>-<word>` (par exemple
`tap-my-agents-red-door` pour `my-agents`). Deux exécutions n’ont jamais la même paire de mots, et des exécutions voisines n’en
partagent aucun. Utilisez cet id pour `stop` une exécution ou la reprendre (passez-le en `session` dans un `run` suivant).

Sans `role`, `run` [apparie la demande](../usage/07-mcp-tools.fr.md#correspondance-des-agents) d’abord aux en-têtes des agents joignables,
puis à un mélange d’en-têtes et de métadonnées de compétences rattachées sur tout le catalogue. Seul un agent joignable
peut gagner. Le jugement d’un plugin ne peut pas l’emporter sur le calculateur de score. Si aucune des deux passes ne trouve, `run` ne démarre rien et renvoie
une erreur commençant par `No agent was matched to this task.` avec les en-têtes joignables les plus proches. Un `role` joignable nommé
explicitement contourne l’appariement. L’appariement exige le modèle d’embeddings local. Les exécutions tournent toujours en
arrière-plan ; la réponse arrive comme message utilisateur au tour suivant. Voir [Outils MCP —
`tap`](../usage/07-mcp-tools.fr.md#outil-tap--lancer-des-agents-depuis-des-taps) pour le schéma complet.

## Questions fréquentes

| Symptôme | À vérifier |
|---------|---------------|
| Le clonage GitHub échoue | Le tap `user/repo` correspond à `user/octomind-repo` ; vérifiez ce dépôt et vos identifiants Git. |
| Les modifications locales n’apparaissent pas | Les liens symboliques sont en direct, mais un cache de manifeste frais l’emporte. Vérifiez le fichier en cache du tag. |
| Un agent retiré se résout encore | Retirer un tap ne supprime pas les manifestes en cache. |
| La découverte échoue sur les métadonnées | Ajoutez des commentaires d’en-tête `# Title:` et `# Description:` non vides avant la première table TOML. |
| L’exécution en arrière-plan attend avant l’initialisation | Remplissez en interactif les valeurs INPUT et ENV avant d’utiliser ACP. |
| Une capacité est indisponible | Vérifiez le fichier de fournisseur choisi, le nom et préfixe exacts et la barrière de domaine à l’exécution. |
| Une surcharge de modèle semble ignorée | Le nom de modèle explicite d’un rôle et la surcharge à l’exécution ont priorité sur `[taps]`. |

Pour des essais de cache de courte durée, utilisez ceci dans `config/config.toml` :

```toml
[registry]
cache_ttl_hours = 0
```

Un fichier existant est tout de même renvoyé avant le rafraîchissement en arrière-plan. Pour forcer une lecture synchrone d’un manifeste
modifié en local, supprimez seulement sa copie en cache :

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## Stockage

Tous les chemins ci-dessous sont relatifs à la racine des données : `OCTOMIND_DATA_DIR` s’il est défini, sinon `~/.local/share/octomind` sous
macOS/Linux ou `%LOCALAPPDATA%/octomind` sous Windows. Les enregistrements de taps sont stockés dans `taps.toml` ; `[taps]` dans
`config/config.toml` contient des surcharges de modèle, pas la liste des sources du registre. Les taps vivent dans `taps/`. Un tap nommé `user/repo`
se trouve à `taps/<user>/octomind-<repo>/` : le premier segment est le nom d’utilisateur et chaque répertoire de dépôt est préfixé
par `octomind-` :

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

Les taps GitHub sont clonés depuis `github.com/<user>/octomind-<repo>` (notez le préfixe `octomind-` du nom de dépôt) et sont synchronisés
pendant le chargement complet des taps, au plus toutes les 15 minutes et aussitôt à la première exécution d’une nouvelle version d’octomind. La découverte
sur le chemin critique utilise les données de taps déjà locales sans synchronisation. Les taps locaux sont des liens symboliques en direct, mais la résolution d’agents utilise toujours
le cache de manifestes distinct décrit ci-dessous. Le `muvon/tap` par défaut est cloné automatiquement à la première utilisation.

Le clone d’un tap GitHub est un miroir en lecture seule : chaque synchronisation le remet à la branche par défaut en amont (le tap intégré : à `[registry] ref`), en écartant les modifications locales,
les commits locaux et les nouveaux fichiers. Si la synchronisation du tap intégré échoue, Octomind affiche une ligne sur stderr (`Could not update tap …; the previous checkout is still in use`) et réessaie au démarrage suivant. Pour personnaliser des agents, utilisez un tap local ou poussez vers le dépôt du tap.

La synchronisation tourne en arrière-plan. Un nom d’agent que le clone n’a pas encore attend la synchronisation démarrée par cette
exécution, jusqu’à 30 secondes, puis est cherché une fois de plus, un agent publié depuis la dernière synchronisation se résout donc au
premier essai.

### Cache des manifestes

Les manifestes d’agents récupérés sont mis en cache à part des dépôts de taps, à :

```text
agents/<tag>.<source>.toml
```

Le `:` d’un tag de variante s’écrit `_`, `acme:reviewer` est donc mis en cache sous `agents/acme_reviewer.<source>.toml`. `<source>` est le tap d’où vient le manifeste ; pour le tap intégré, il contient aussi le `[registry] ref`, les caractères autres que lettres, chiffres, `-` et `.` étant écrits `_`. Un manifeste mis en cache depuis un autre tap ou une autre ref est un autre fichier, changer `[registry] tap` ou `ref` n’en sert donc jamais un ancien.

La durée de vie du cache est réglée par `[registry] cache_ttl_hours` dans votre configuration (défaut `24`) :

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

Quand un manifeste en cache est **frais**, il est utilisé directement. Quand il est **périmé mais présent**, la copie en cache est renvoyée
immédiatement et rafraîchie en arrière-plan : une modification peut donc rester cachée jusqu’à l’expiration et un rafraîchissement réussi en
arrière-plan. Changer la priorité des taps ou retirer un tap n’invalide pas ce cache indexé par tag. Sans cache, le
manifeste est récupéré de façon synchrone dans les taps (le premier trouvé gagne) et écrit dans le cache.

Les réponses persistées à `{{INPUT:KEY}}` se trouvent à côté du cache, dans `inputs.toml` sous la racine des données.

> Un tag `<name>@version` est accepté (le segment `@version` est analysé) mais n’est pas encore utilisé : l’épinglage de version
> n’est pas encore appliqué.

## Voir aussi

- [Gestion des taps](../../src/agent/taps.rs), [création de squelettes](../../src/agent/tap_scaffold.rs) et [résolution des
  manifestes](../../src/agent/resolver.rs).

- [Analyse du registre et des capacités](../../src/agent/registry.rs), [substitution des entrées](../../src/agent/inputs.rs),
  [scripts de dépendances](../../src/agent/deps.rs) et [outil tap](../../src/mcp/orchestration/tap.rs).

- [Outils MCP](../usage/07-mcp-tools.fr.md) : arguments des outils tap, runtime et agent.
- [Compétences](../usage/15-skills.fr.md) : rédaction et règles d’activation des compétences.
- [Workflows](../usage/09-workflows.fr.md) : fichiers de workflows des taps et exécution en CLI.
- [Référence de configuration](../reference/03-config-reference.fr.md) : réglages des rôles et des modèles.
- [Protocole ACP](02-acp-protocol.fr.md) : protocole utilisé par les exécutions de tap, dans le processus de la session ou par le stdio d’un enfant.
