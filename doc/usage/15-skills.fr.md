# Compétences d’agent : compétences et validateurs à activation automatique

Les compétences chargent dans une session d’agent Octomind des instructions et ressources réutilisables, avec activation et validateurs optionnels. Ce guide
couvre l’usage des compétences, leurs règles d’activation et la rédaction de leurs métadonnées.

## Pour commencer

Créez une compétence de projet depuis la racine du projet, puis démarrez une nouvelle session pour que son réservoir d’activation automatique l’inclue :

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

Activez-la à la main, ou envoyez une nouvelle demande comme `Review the current changes and report concrete findings.` :

```text
/skill
/skill project-review
```

Retaper `/skill project-review` la désactive. Les `domains:` et `rules:` de cette compétence de projet ne restreignent pas
l’activation manuelle. Utilisez une référence qualifiée `namespace/name` pour charger les instructions de la compétence de tap d’un autre agent.

## Fonctionnement des compétences

Une compétence est un répertoire contenant un fichier `SKILL.md` (métadonnées en frontmatter + corps d’instructions). Quand elle est activée, le
corps d’instructions est injecté dans le contexte de la session, donnant à l’IA des connaissances propres à un domaine.

> Les taps sont nouveaux pour vous ? Les compétences sont le plus souvent distribuées par des taps. Voir [Système de taps](../integration/04-tap-system.fr.md) pour en
> ajouter un (par exemple, enregistrez votre tap local avec `octomind tap myorg/my-skills ./my-skills`) avant qu’une compétence de tap
> devienne disponible.

### Emplacements des compétences

Pour les noms nus, Octomind découvre les compétences dans cet ordre, avec une déduplication **le premier gagne** sur le `name` du frontmatter :

1. **Taps** (priorité la plus haute) : `<tap>/agents/<namespace>/skills/<name>/SKILL.md` pour l’espace de noms de la session courante
2. **Répertoire universel du projet** : `<workdir>/.agents/skills/<name>/SKILL.md`
3. **Répertoire universel global** : `~/.agents/skills/<name>/SKILL.md`
4. **Plugins d’agent** : compétences sous les racines de plugins découvertes (`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **Compétences qu’un plugin enregistre** : par exemple, les compétences que le plugin Besydr génère à partir des sessions passées ; toujours la priorité la plus basse

Au démarrage, Octomind déplace les compétences encore présentes dans `~/.config/agents/skills/` vers `~/.agents/skills/`, en laissant dans l’ancien dossier toute compétence dont le nom y existe déjà et en journalisant le conflit.

Pour donner une spécialité à un agent, ajoutez une compétence, pas un nouvel agent ; une variante est l’exception (voir [Compétence ou variante](../integration/04-tap-system.fr.md#compétence-ou-variante)).
Un espace de noms est un répertoire `agents/<namespace>/` d’un tap. Son agent de base a le tag `<namespace>` et ses variantes
`<namespace>:<variant>` ; voir [Système de taps](../integration/04-tap-system.fr.md#disposition-dun-tap). Les listes manuelles montrent les compétences de tap
de tous les espaces de noms d’agents installés. Utilisez un nom nu pour une compétence de l’espace de noms courant et
`namespace/name` pour un autre. Un chargement d’un autre espace de noms n’injecte que les instructions : il n’active
pas les capacités de la compétence, n’expose pas ses ressources jointes et ne lance pas son validateur. Exécutez ou déléguez au propriétaire
si la tâche a besoin de ses outils. Les chargements entre espaces de noms sont effacés au changement d’espace de noms. L’ancien répertoire de premier niveau
`<tap>/skills/` n’est pas parcouru ; déplacez ces compétences sous leur espace de noms propriétaire et retirez `domains:`.

Un paquet de compétences dans l’un des répertoires universels fonctionne sans tap. Les compétences de plugins gèrent le listage et le chargement manuel ou par environnement,
mais l’activation automatique ne cherche pour l’instant que dans les taps, les répertoires universels et les compétences qu’un plugin enregistre.
Les [Skills over MCP](07-mcp-tools.fr.md#skill--gestion-des-compétences-des-taps) sont découverts séparément par l’outil `skill`
et demandent une approbation interactive pour se charger. La propriété par espace de noms des taps ne s’applique pas aux compétences locales, de plugin ou MCP.

## Configuration

Le modèle livré contient cette section `[skills]`. Tous les champs sauf `activation_advice` sont obligatoires. Modifiez la
section existante au lieu de remplacer votre configuration par un fragment :

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## Activer des compétences

**1. Variable d’environnement** : précharger des compétences au début de la session :
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. Activation automatique** : les `rules:` déclaratives du frontmatter comparent le contexte du projet et du message (par exemple,
`Cargo.toml` existe et l’utilisateur mentionne Rust). Pour une compétence de tap, le répertoire propriétaire limite ces règles à
son espace de noms. Une compétence de projet ou globale a besoin d’une entrée `domains:` correspondante ou de `"*"` pour rejoindre le réservoir
d’activation automatique. L’activation automatique sur la saisie saute les compétences déjà actives ; la voie d’intention de capacité de l’exécution
peut aussi évaluer les règles de compétences.

**3. Manuelle** : par la commande `/skill` ou l’outil MCP `skill` :
```text
/skill project-review
```

Pour l’outil MCP `skill` destiné à l’IA, utilisez cet objet d’arguments pour une activation manuelle :

```json
{"action":"use","name":"project-review"}
```

**4. Étape de workflow** : mettez `skills = ["spec-authoring"]` sur une étape avec `role = "developer"` pour précharger la compétence de tap de cet espace de noms. Une étape de workflow ne peut pas charger une compétence de tap d’un autre espace de noms.

### Structure du répertoire d’une compétence

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

Quand une compétence est activée, les fichiers directs de `scripts/`, `references/` et `assets/` (pas les descendants imbriqués) sont
listés (avec leurs chemins absolus) dans une section `## Skill Resources` ajoutée au bloc de compétence injecté, pour que l’IA
les ouvre à la demande par `shell`/`view`.

## Format de SKILL.md

### Frontmatter

Cet exemple vaut pour une compétence du répertoire `.agents/skills/` de projet ou global. Omettez `domains:` pour les compétences de tap.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

L’analyseur d’Octomind lit exactement ces clés : `name`, `description`, `compatibility`, `license`, `allowed-tools`,
`capabilities`, `domains` et `rules`. Toute autre clé (dont le `title` de la spécification AgentSkills) est ignorée en silence :
l’ajouter ne fait rien. La compétence n’est chargée que si **`name` et `description` sont tous deux présents** ; s’il en manque un,
la compétence est entièrement sautée.

| Champ | Obligatoire | Description |
|-------|----------|-------------|
| `name` | oui | Par convention, un nom en minuscules avec des traits d’union. Sert d’identifiant de la compétence. Doit être égal au nom du répertoire pour pouvoir être activée par son nom (`use`/`forget`/activation automatique cherchent `skills/<name>/` et vérifient que le `name` du frontmatter correspond). Les compétences de tap exigent aussi cette correspondance pour apparaître dans les listes de `/skill` et de `skill`. |
| `description` | oui | Ce que fait la compétence et quand l’utiliser. |
| `capabilities` | non | Capacités à charger automatiquement à l’activation. Séparées par des espaces ou `["git", "memory"]`. |
| `domains` | non | Espaces de noms pour l’activation automatique de projet ou globale : le tag d’agent sans son `:<variant>`. Les compétences de tap ignorent ce champ ; le répertoire propriétaire fait autorité. |
| `allowed-tools` | non | Noms d’outils attendus séparés par des espaces, pas des permissions. Les résultats list/use du `skill` MCP avertissent des outils manquants ; la liste de la commande slash ne montre pas cet avertissement. |
| `license` | non | Nom de licence (par exemple `Apache-2.0`). |
| `compatibility` | non | Exigences d’environnement en texte libre (montrées par la liste de compétences MCP). |
| `rules` | non | Règles d’activation déclaratives. Chaque ligne `- ` est un groupe OU ; les contrôles d’une ligne séparés par des espaces sont combinés par ET. Vide = aucune correspondance déclarative. |

L’analyseur est un petit lecteur de frontmatter ligne par ligne, pas un chargeur YAML général. Gardez les métadonnées sur une ligne ; utilisez
des valeurs séparées par des espaces ou des tableaux en ligne pour `domains` et `capabilities`. Évitez les commentaires en fin de valeur : `domains:
developer # review` ajouterait des domaines parasites. Les clés inconnues sont ignorées ; les longueurs et conventions de nommage de name/description
ne sont pas validées.

### Corps

Le corps après le frontmatter contient les instructions, comme dans l’exemple `project-review` complet ci-dessus. Gardez des actions
concrètes et placez la matière plus longue dans `references/` pour que l’agent la lise au besoin.

## Règles d’activation déclaratives

Le champ `rules:` du frontmatter de SKILL.md définit quand une compétence doit s’activer automatiquement. Les règles sont évaluées dans le processus (aucun
script lancé) à chaque nouveau message utilisateur qui porte assez d’intention (voir [Filtrage d’activation](#filtrage-dactivation)
ci-dessous).

### Logique

- Chaque ligne `- ` est un **groupe OU** : si **un** groupe correspond, la compétence s’active.
- Les contrôles d’une ligne séparés par des espaces sont en **ET** : **tous** doivent correspondre pour que le groupe s’active.
- Des `rules:` vides ou absentes signifient aucune correspondance déclarative.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### Types de contrôles

| Contrôle | Syntaxe | Description |
|-------|--------|-------------|
| `file` | `file(pattern)` | Un fichier ou glob existe dans le répertoire de travail. Exemple : `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | Correspondance de mot entier, sans égard à la casse, avec le message utilisateur. Exemple : `content(rust)` correspond à « rust » mais pas à « thrust » |
| `grep` | `grep(pattern)` ou `grep(pattern, glob)` | Cherche dans le contenu des fichiers du répertoire de travail (respecte .gitignore). Un glob avec `/` correspond au chemin depuis le répertoire de travail, sans `/` au nom du fichier. Exemple : `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` ou `env(VAR=val)` | La variable d’environnement est définie et non vide, ou égale à une valeur précise. Exemple : `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | Correspondance regex avec le contenu du message utilisateur. Exemple : `match(\brust\b)` |
| `bin` | `bin(name)` | Un exécutable est trouvable dans le PATH selon les règles de la plateforme. Exemple : `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | Sous-chaîne, sans égard à la casse, du nom de la session courante. Exemple : `session(octomind)` correspond à « 260421-octomind-a1b2 » |
| `workdir` | `workdir(pattern)` | Sous-chaîne, sans égard à la casse, du chemin du répertoire de travail. Exemple : `workdir(rust)` correspond à « /home/dev/rust-project » |
| `semantic` | `semantic(phrase)` ou `semantic(phrase, threshold)` | Correspondance cosinus d’embeddings locaux de `phrase` avec le message utilisateur (via `muvon/octomind-embed`). Se déclenche quand le cosinus ≥ seuil (défaut `0.68`). Exemple : `semantic(deploying to production)` peut reconnaître des reformulations quand leur score calculé atteint le seuil. |

### Contexte d’évaluation

- **`file`**, **`grep`**, **`workdir`** : évalués contre le répertoire de travail du projet.
- **`content`**, **`match`**, **`semantic`** : évalués contre le texte du message utilisateur.
- **`env`** : évalué contre les variables d’environnement.
- **`bin`** : évalué contre le PATH du système.
- **`session`** : évalué contre le nom de la session courante.
- Les compétences déjà actives sont sautées.

### Filtrage d’activation

L’activation automatique ignore certains messages, pour qu’un mot isolé ne démarre pas des serveurs MCP dont vous n’avez pas besoin :

- **Filtre d’intention** : le message doit avoir **au moins 8 caractères non blancs** (après retrait du XML). De courts
  acquiescements comme `try`, `ok`, `do it` ou `fix bug` ne déclenchent jamais de compétence (ni de capacité).
- **Retrait des blocs XML** : les blocs `<tag>...</tag>` (contenu `<skill>` injecté, retours `<validation>`, journaux collés,
  balises système) sont retirés du message avant toute évaluation `content`/`match`/`semantic`, le contexte injecté
  ne peut donc pas créer de faux positifs.
- **Abstention sémantique en cas d’égalité** : quand chaque groupe de règles correspondant contient un contrôle `semantic(...)`, il doit gagner avec une marge
  de **0,05** de cosinus sur le meilleur candidat sémantique suivant du réservoir ; si deux compétences sont presque à égalité,
  **aucune** ne s’active. Un groupe correspondant sans contrôle sémantique contourne cette marge ; ajouter `file(...)` à
  un groupe sémantique ne la contourne pas. Les contrôles `semantic` valent `false` quand le modèle d’embeddings n’est pas prêt.

### Limitation par domaine

Les compétences de projet et globales utilisent `domains:` pour limiter les espaces de noms qui évaluent leurs règles :

```yaml
domains: developer devops
```

- La correspondance utilise l’espace de noms du tag de rôle : `developer` et `developer:acme` correspondent tous deux à
  `domains: developer`. `domains: "*"` correspond à tout espace de noms.
- Omettre `domains:` tient une compétence de projet ou globale hors du réservoir d’activation automatique sans
  empêcher l’activation manuelle ni le préchargement explicite.
- Les compétences de tap déduisent leur portée d’activation automatique et de préchargement de `agents/<namespace>/skills/`. Un champ `domains:`
  dans une compétence de tap ne change pas cette portée. Les références qualifiées d’un autre espace de noms ne servent qu’aux chargements manuels.

## Variable d’environnement : OCTOMIND_SKILLS

Précharger des compétences au début de la session. Les valeurs sont des noms exacts de compétences séparés par des virgules :

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- Les compétences sont chargées au démarrage et marquées comme chargées par l’environnement ; une compression `/done` réussie omet leurs blocs injectés,
  tandis que la compression automatique préserve les blocs de compétences actives
- Les règles déclaratives ne sont pas évaluées pour les compétences chargées par l’environnement
- Utilisez des noms nus. Pour les compétences de tap, seul l’espace de noms courant est admissible. Les sources de projet, globales et autres hors tap
  gardent leur ordre de recherche habituel.
- Les noms de compétences inconnus sont sautés avec un avertissement
- Aucun alias, sous-chaîne, glob ni recherche sémantique n’est appliqué à `OCTOMIND_SKILLS`
- Les compétences déjà actives ne sont pas réinjectées

## Script validate

Un script exécutable optionnel nommé `validate` dans le répertoire propre de la compétence (`<tap>/agents/<namespace>/skills/<name>/validate` pour une compétence de tap) contrôle la réponse de l’assistant. La validation
automatique ne cherche pour l’instant que dans les répertoires de taps : un validateur d’un répertoire universel ou d’un plugin n’est pas lancé par cette voie,
et un chargement manuel d’un autre espace de noms n’enrôle aucun validateur. Activez `[skills].auto_validation` pour l’utiliser.

**Protocole :**

- Tourne seulement sur le message final de l’assistant (fin de tour)
- Sous Unix, le script doit être exécutable ; Windows fait passer les scripts par Git Bash
- `argv[1]` = `"assistant"` (toujours : le script reçoit la réponse de l’assistant)
- `stdin` = le contenu du message de l’assistant
- Tourne dans le répertoire de travail du projet
- **exit 0** = la sortie est valide (remet aussi à zéro le compteur de tentatives de la compétence)
- **un échec (nouvelle tentative + retour au LLM)** exige **une sortie non nulle ET une sortie capturée non vide**. La sortie capturée est
  stderr, ou stdout si stderr est vide. Une sortie non nulle sans rien sur stderr/stdout ne donne **aucun retour**
  et n’incrémente **pas** le compteur : n’écrivez donc pas un `exit 1` muet en espérant que le modèle soit corrigé.

Par exemple, copiez la compétence `project-review` précédente dans l’espace de noms `developer` d’un tap local et ajoutez ce validateur. Il vérifie que la réponse énonce ses
limites de validation et émet un retour exploitable en cas d’échec :

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

Activez la validation dans la configuration existante et démarrez une nouvelle session :

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

Le modèle obtient un tour de plus pour corriger le problème. Les tentatives sont plafonnées par `max_retries` de la configuration `[skills]`.

## Chargement automatique des capacités

Quand une compétence déclare des noms de capacités de vos taps installés, par exemple :

```yaml
capabilities: git memory
```

L’activation alors :

1. Résout les capacités nommées et les fichiers de fournisseurs choisis depuis les taps.
2. Saute les capacités dont des variables d’environnement requises manquent, tout en activant le corps de la compétence.
3. Lance les scripts d’installation d’une capacité qui apporte une commande plutôt qu’un serveur, comme le fait `capability enable`.
   S’ils échouent, la compétence s’active sans cette capacité et le résultat le dit.
4. Active les serveurs sous-jacents avec seulement les outils que chaque capacité autorise, et note les serveurs chargés par la compétence pour
   les libérer plus tard. Un serveur partagé par deux capacités garde les outils exposés et ajoute ceux qu’autorise la suivante.
5. Sur un serveur que le rôle fait déjà tourner, rend disponibles les outils accordés par la capacité pendant que la compétence est active, même
   quand la liste d’outils du rôle les cache. Un rôle dont le manifeste accorde des paires `server:tool` exactes ne reçoit rien en plus.

Oublier une compétence décrémente ces références de serveurs et retire les outils qu’elle avait accordés sur les serveurs du rôle, sauf ceux
qu’une autre capacité ou une autre compétence active accorde encore. Un serveur partagé est désactivé ou retiré quand la dernière référence suivie est
libérée. C’est distinct de la LRU en mode direct de l’outil capability et cela n’applique pas son filtre de domaine. Les compétences de plugins peuvent
aussi charger les serveurs du `mcp.json` du plugin.

Pour des capacités `memory`/`codesearch` installées avec ces fichiers de fournisseurs, remplacez le fournisseur dans la configuration :

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

Pour les métadonnées de capacités, le routage sémantique, les références qualifiées par tap et `OCTOMIND_CAPABILITIES`, voir [Efficacité en
tokens](16-token-efficiency.fr.md).

## La commande /skill

Lister ou activer et désactiver des compétences en interactif pendant une session :

| Commande | Effet |
|---------|--------|
| `/skill` | Lister les compétences actives d’abord, puis par ordre alphabétique ; 15 par page |
| `/skill 2` | Montrer la page deux, si elle existe |
| `/skill *review*` | Filtrer noms et descriptions par un motif `*` sans égard à la casse |
| `/skill *review* 2` | Montrer la page deux de la liste filtrée |
| `/skill project-review` | Activer ou désactiver le nom exact |
| `/skill developer/spec-authoring` | Activer ou désactiver les instructions de cette compétence de tap depuis l’extérieur de `developer` |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

La complétion par Tab propose les noms nus et les références de tap qualifiées après `/skill `.

### Outil MCP `skill`

L’outil `skill` destiné à l’IA expose trois actions : `list`, `use` et `forget`. L’action `list` accepte en option les paramètres
`pattern` (filtre de sous-chaîne sur nom/description), `offset` et `limit` (défaut `20`) pour la pagination. Passez
l’un de ces objets d’arguments à l’outil `skill` :

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## Liste de contrôle pour la rédaction

Aucun outil de lint n’est livré. Quand vous rédigez une compétence, vérifiez à la main :

- `SKILL.md` a un frontmatter valide avec `name` et `description` (l’absence de l’un écarte la compétence en silence).
- Le `name` du frontmatter correspond au nom du répertoire de la compétence (requis pour `use`/`forget`/activation automatique).
- Si vous livrez un script `validate`, rendez-le exécutable (`chmod +x`) : un script non exécutable ne se lance pas en
  fin de tour.
- Un script `validate` censé corriger le modèle doit sortir avec un code non nul **et** écrire sur stderr/stdout ; un `exit 1` muet
  ne produit aucun retour.

## Questions fréquentes

**Pourquoi ma règle ne s’est-elle pas activée ?** Vérifiez que la compétence est à un emplacement automatique pris en charge et que son nom correspond au
répertoire. Pour une compétence de tap, comparez `agents/<namespace>/skills/` à l’espace de noms de la session. Pour une compétence de projet ou globale, vérifiez que `domains:` contient l’espace de noms ou `*`. Redémarrez après avoir ajouté une compétence, et envoyez une demande d’au moins
huit caractères non blancs. Utilisez `/skill project-review` pour tester séparément le chargement manuel.

**Pourquoi la validation n’a-t-elle pas tourné ?** Elle est désactivée par défaut et le lanceur ne cherche que dans les taps. Vérifiez le bit exécutable sous
Unix. `validation_timeout = 0` signifie une heure dans l’implémentation actuelle, pas une attente illimitée. Les dépassements de délai et les erreurs de
lancement sont journalisés en débogage ; ils ne génèrent aucun retour de réparation au modèle.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**Pourquoi des outils manquent-ils après l’activation ?** `allowed-tools` n’installe ni n’autorise d’outils. Le chargement des capacités peut
échouer ou sauter des variables d’environnement requises manquantes alors que le corps de la compétence s’active. Examinez le résultat list/use de l’outil `skill`
destiné à l’IA et la configuration de vos capacités installées.

## Références du code source

| Surface | Source |
|---------|--------|
| Métadonnées, découverte et actions d’outil | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| Activation, chargement par environnement et validateurs | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| Commande slash | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| Défauts et configuration | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| Limite de compression | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## Voir aussi

- [Système de taps](../integration/04-tap-system.fr.md)
- [Outils MCP](07-mcp-tools.fr.md)
- [Apprentissage entre sessions](13-learning.fr.md)
- [Efficacité en tokens](16-token-efficiency.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
