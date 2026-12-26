# Workflows : workflows d’IA multi-agents à plusieurs étapes

Les workflows d’agents d’IA lancent des tâches répétables à plusieurs étapes depuis des TOML locaux ou des taps installés, dans votre terminal. Ce guide couvre
l’exécution séquentielle, parallèle, en boucle, conditionnelle et en graphe pour l’automatisation en CLI.

## Pour commencer

Enregistrez ceci dans `myflow.toml`. `assistant` est l’agent par défaut, et il est fourni avec le tap intégré :

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

Les vraies exécutions montrent la progression et les réponses sur stderr. Pour un stdout structuré, utilisez `--format jsonl` ; sans lui, stdout est
vide. `--dry-run` affiche un plan sans lire stdin ni lancer d’étapes.

Pour le prétraitement de la saisie dans une session, voir [Garde-fous](18-guardrails.fr.md#garde-fou-pipe--transformation-de-la-saisie-avant-le-modèle).

## Principe

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

Un fichier de workflow est un document TOML portable. Vous n’ajoutez rien à son sujet dans la configuration principale. Ses rôles et les outils requis
doivent déjà se résoudre. Chaque étape appelle `octomind run --format jsonl`, lit le journal d’événements JSONL en flux, cumule le texte de l’assistant et les totaux de coût et de tokens,
puis transmet la sortie capturée à l’étape suivante.

## Choisir un workflow

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- Le fichier local choisi ou le workflow de tap récupéré est analysé en TOML et validé avant la lecture de stdin. `--dry-run`
  ne lit donc jamais stdin. Les workflows de taps sont en plus limités aux rôles de taps publics ; les fichiers locaux non.
- stdin est requis pour une vraie exécution (pas pour `--dry-run`). Un stdin de terminal (rien par pipe) comme un stdin en pipe vide
  (vide après retrait des espaces) échouent avec la même erreur : `workflow requires input via stdin`.
- stderr reçoit le message d’assistant de chaque étape (rendu en markdown quand `enable_markdown_rendering` est activé), les lignes
  de progression, les statistiques par étape, les avertissements et le total final : la vue humaine. **stdout est vide par défaut** ; passez `--format
  jsonl` pour un résultat lisible par machine sur stdout (événements `assistant` par étape + `cost` final ; voir [Sortie lisible par
  machine](#sortie-lisible-par-machine--format-jsonl)), ou `--dry-run` pour afficher le plan.

## Format de fichier

Enregistrez l’exemple complet suivant dans `my-workflow.toml`. Le `role` d’une étape est un nom d’agent ; les exemples utilisent
`developer`, ou vous pouvez mettre le nom d’un `[[roles]]` local. Une étape qui demande une spécialité liste les compétences à précharger,
par exemple `skills = ["spec-authoring"]`. Les noms de modèles montrés sont des surcharges explicites, pas
des défauts livrés ; ils doivent être disponibles chez votre fournisseur configuré.

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

Lancez ce fichier après l’avoir enregistré :

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## Routage en graphe

Les workflows ordonnés restent le défaut. Pour relier les mêmes types d’étapes en graphe de flot de contrôle borné, déclarez `entry`,
`max_transitions` et des `[[edges]]` ordonnées :

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

Les arêtes d’un nœud sont testées dans l’ordre de déclaration. Une arête conditionnelle teste la sortie du nœud qui vient de se terminer, sauf si
`when.output` nomme une autre sortie disponible. Chaque nœud a besoin d’exactement une arête inconditionnelle, déclarée en dernier ; `$end` est la
cible terminale réservée. Les cycles sont autorisés, et `max_transitions` borne strictement le nombre total d’exécutions de nœuds.

Tous les types d’étapes existants sont des nœuds de graphe, la composition n’exige donc aucune syntaxe récursive : un bloc parallèle peut router
vers une boucle, un bloc conditionnel, un autre bloc parallèle ou un nœud antérieur. Sans `entry` ni `[[edges]]`,
le comportement par ordre de déclaration ne change pas. Un cycle revue parallèle/correction prêt à l’emploi est disponible à
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml).

## Substitution de variables

Chaque prompt d’étape est développé en **trois passes** :

**Passe 1 : variables du workflow.** Partout dans un prompt, `{{name}}` est remplacé par :

| Variable           | Valeur                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | Le contenu brut de stdin (sans espaces de bord)                                        |
| `{{step_name}}`    | La sortie texte complète d’une étape déjà terminée (par son nom)          |
| `{{parallel_step}}`| Le nom d’un **bloc** parallèle → les sorties de toutes les sous-étapes jointes ; le nom d’une sous-étape démultipliée → les sorties de toutes ses répliques jointes (voir [Parallèle](#mode-parallel--true-active-le-parallélisme)). Dans un **bloc parallèle dynamique** (avec `match`), le nom du bloc est la variable de boucle par élément dans le modèle et devient la sortie jointe du bloc après le déploiement (voir [Déploiement dynamique](#déploiement-dynamique-match)). |

Un `{{var}}` inconnu est laissé **tel quel** dans cette passe pour que la suivante le prenne comme variable intégrée.

**Passe 2 : espaces réservés intégrés.** Ensuite, ces variables intégrées sont développées, comme dans le chat (sans guillemets, écrites nues dans
le prompt) :

| Espace réservé      | Se développe en                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | Date et heure courantes                                       |
| `{{CWD}}`        | Répertoire de travail du projet                               |
| `{{SHELL}}`      | Shell détecté                                          |
| `{{OS}}`         | Système d’exploitation                                        |
| `{{BINARIES}}`   | Binaires de développement disponibles dans le PATH                    |
| `{{ROLE}}`       | Le nom de rôle résolu                                  |
| `{{SYSTEM}}`     | Résumé des informations système                                     |
| `{{CONTEXT}}`    | Contexte du projet regroupé                                  |
| `{{GIT_STATUS}}` | `git status` du répertoire de travail                   |
| `{{GIT_TREE}}`   | Arborescence des fichiers suivis par Git                                   |
| `{{README}}`     | Contenu du README du projet                                 |

> Les contrôles lancés avant la première étape acceptent les variables intégrées ci-dessus. Un `{{var}}` qui n’est ni `{{input}}`, ni un nom d’étape déclaré, ni l’une de ces variables intégrées est refusé comme *unknown variable* avant l’exécution de la moindre étape.

**Passe 3 : inclusion de fichiers de contexte.** Tout bloc `<context>path</context>` ou `<context>path:start:end</context>` est
remplacé par le contenu du fichier nommé rendu en XML (comme le fait le chat). Utilisez `path:start:end` pour
n’inclure qu’une plage de lignes. Comme cela s’applique à chaque prompt d’étape, une étape peut aussi émettre un bloc `<context>src/main.rs</context>`
dans *sa propre* réponse, et l’étape suivante qui interpole `{{that_step}}` recevra le fichier inclus.

Dans les workflows ordonnés, les références en avant (`{{later}}` depuis une étape antérieure) sont refusées avant l’exécution. Les workflows en
graphe autorisent les sorties déclarées dans n’importe quel ordre du fichier, mais échouent à l’exécution si la route choisie ne les a pas produites.
Les noms d’étapes doivent être uniques dans tout le fichier, sous-étapes comprises. Les blocs `<context>` utilisent des chevrons plutôt
que `{{ }}`, ils ne sont donc pas traités comme des références de variables.

Par exemple, ajoutez cette étape séquentielle après `spec` pour inclure à la fois sa sortie et un fichier source :

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## Types d’étapes

### Séquentielle (défaut)

Lance `octomind run` une fois avec le prompt résolu. Aucun drapeau nécessaire : toute table `[[steps]]` sans
`parallel`/`loop`/`conditional = true` est séquentielle.

Champs optionnels de toute étape séquentielle (sous-étapes des blocs parallel/loop/conditional comprises) :

| Champ | Défaut | Description |
|-------|---------|-------------|
| `session` | `"fresh"` | Politique de réutilisation de session (voir [Modes de session](#modes-de-session)) |
| `timeout` | `0` | Secondes avant l’arrêt du sous-processus ; 0 = sans délai |
| `retries` | `0` | Tentatives en plus en cas de sortie non nulle ou de sortie vide |
| `model` | _(défaut du rôle)_ | Remplace le modèle principal pour cette étape ; format `provider:model` (par exemple `anthropic:claude-sonnet-4-6`). Transmis en `--model` au sous-processus. Ne doit pas être vide s’il est indiqué. |
| `workdir` | _(cwd de l’orchestrateur)_ | Répertoire de travail de l’enfant ; les chemins relatifs se résolvent depuis le cwd de l’orchestrateur. Doit exister et être un répertoire à l’exécution. |
| `skills` | _(environnement hérité)_ | Liste de noms de compétences à charger de force dans le sous-processus avant son premier tour. Transmise en `OCTOMIND_SKILLS` (jointe par des virgules) : le même mécanisme de chargement par l’environnement qu’une session interactive. Une skill impossible à charger fait échouer l’étape avec `Skill <name> not found`. |
| `capabilities` | _(environnement hérité)_ | Noms exacts de capacités installées à charger de force avant le premier tour. Transmis en `OCTOMIND_CAPABILITIES` (joints par des virgules) ; ni alias ni correspondance floue. |
| `readonly` | `false` | Démarre l’agent de l’étape avec `--readonly` : seuls les outils dont l’annotation MCP `readOnlyHint` est vraie sont proposés et peuvent tourner, il n’a donc ni shell ni délégation. Doit valoir `true` ou `false`. |

### Mode `parallel` : true active le parallélisme

Les sous-étapes tournent en même temps et sont rassemblées avant la fin du bloc. L’étape de premier niveau suivante ne démarre qu’après la fin de
toutes les sous-étapes. Les sous-étapes ne peuvent pas se référencer entre elles, seulement la portée extérieure.

Un champ `session = "continue"` sur une sous-étape parallèle est **ignoré en silence** : les sous-étapes parallèles tournent toujours avec une
session neuve. La réutilisation de session continue vaut pour l’exécution séquentielle, y compris les itérations de boucle et les visites répétées
en graphe.

**Champs du bloc** (sur la table `[[steps]]` avec `parallel = true`) :

| Champ | Défaut | Description |
|-------|---------|-------------|
| `min_success` | _(toutes)_ | Nombre minimal de répliques (comptées sur tout le bloc, après expansion de `count`) qui doivent réussir pour que le bloc passe. Permet à un déploiement de tolérer une branche capricieuse. Hors limites → erreur préalable. |
| `max_parallel` | _(illimité)_ | Plafond de répliques simultanées (limité par sémaphore). Omettez-le pour tout lancer d’un coup. Doit être ≥ 1. |

**Des modèles ou des prompts différents** sont simplement des sous-étapes nommées : chacune porte son `model` et son `prompt`.
Il n’y a pas de champ spécial de « balayage de modèles » ; copiez un bloc `[[steps.run]]` par branche (les noms sont uniques, chaque branche est donc
référençable). Le seul champ de déploiement est `count`, pour répéter une même sous-étape :

| Champ | Défaut | Description |
|-------|---------|-------------|
| `count` | _(1)_ | Lance cette sous-étape N fois **à l’identique** : mêmes `role`, `model` et `prompt`. L’échantillonnage peut donner des sorties différentes ; un agrégateur choisit ou fusionne ensuite la meilleure (échantillonnage « meilleur sur N »). C’est un raccourci pour copier N fois le même bloc. Doit être ≥ 2. Valide **seulement** sur une sous-étape parallèle ; refusé ailleurs. |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**Variables d’agrégation.** Une fois un bloc parallèle terminé, deux sortes de `{{var}}` deviennent disponibles aux étapes suivantes :

- `{{<sub-step-name>}}` : une sous-étape avec `count` donne **toutes les sorties de ses répliques jointes** sous des en-têtes `── <name> #N ──`.
  Une sous-étape simple donne sa seule sortie brute, comme avant.
- `{{<parallel-step-name>}}` : donne **la sortie (agrégée) de toutes les sous-étapes jointes**, un agrégateur peut donc
  référencer tout le bloc d’un coup au lieu de lister chaque branche.

Les répliques en échec (sous `min_success`) sont sautées dans les deux jointures.

### Déploiement dynamique (`match`)

Tout ce qui précède est **statique** : les branches sont fixées dans le fichier. Pour déployer un nombre de branches **déterminé à l’exécution**
(par exemple une étape de planification émet une liste et vous voulez une branche par élément), ajoutez une regex `match` au bloc parallèle. Sa
présence fait passer le bloc en mode **dynamique** :

- `match` est une regex appliquée à la sortie `source` nommée explicitement. Chaque correspondance est une branche.
- Le bloc a **exactement une** sous-étape : le modèle par élément.
- Le nom du bloc est la **variable de boucle**. Dans le modèle, `{{<block-name>}}` donne *l’élément correspondant à
  cette branche* (une tâche). La sortie de chaque branche s’accumule sous le **nom de la sous-étape**, une étape ultérieure lit donc
  `{{<sub-step-name>}}` pour obtenir *toutes les branches jointes*.
- Texte d’un élément = **groupe de capture 1** de la regex (elle doit en définir un). Espaces retirés ; les correspondances vides sont écartées.
- Le nombre de branches est inconnu avant l’exécution. `max_parallel` borne la concurrence ; `max_cost` s’applique aussi pendant que les
  branches s’exécutent (voir le budget de coût) ; `min_success` est un nombre absolu.

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` permet au corps d’une tâche de s’étendre sur plusieurs lignes ; `(.*?)` est non gourmand, chaque `<task>…</task>` est donc son propre élément. Les deux noms jouent
des rôles distincts pendant le déploiement : `{{research}}` (le bloc) est la variable de boucle (une tâche par branche), tandis que
`{{researcher}}` (la sous-étape) accumule la sortie de chaque branche. Une fois le bloc terminé, `{{researcher}}` et
la sortie propre au bloc `{{research}}` contiennent le résultat joint. Une copie prête à l’emploi se trouve à
[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml).

### Boucle (`loop = true`)

Les sous-étapes tournent à la suite à chaque itération. Entre les itérations, `exit_when` est vérifié sur la sortie de l’étape
nommée :

- `exit_when = { output = "tester", contains = "NO ISSUES" }` : correspondance de sous-chaîne
- `exit_when = { output = "tester", matches = "^PASS" }` : correspondance de regex Rust
- omettez `output` pour tester la sortie de l’étape la plus récente

Si `max_iterations` est atteint sans sortie, la boucle se termine avec les sorties de la dernière itération et un avertissement sur stderr
(le workflow **n’échoue pas**).

### Conditionnelle (`conditional = true`)

`condition` teste la sortie d’une étape antérieure (même forme que `exit_when`). En cas de correspondance, les noms de `on_match` s’exécutent ; sinon
`on_no_match`. Les noms de sous-étapes sautées valent une chaîne vide dans les substitutions suivantes.

Omettre `output` dans la `condition` teste la dernière étape terminée. Si **aucune** étape n’est encore terminée (l’étape conditionnelle est la première), le workflow échoue avec `conditional step '<name>': no prior step output to test`.

## Modes de session

| Mode                          | Comportement                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"` (défaut) | Nouvelle session à chaque appel ; l’historique antérieur n’est pas réutilisé. Les fichiers de session et les effets des outils peuvent persister.                 |
| `session = "continue"`        | Première exécution : nouvelle session, l’ID est retenu. Les exécutions suivantes (itération 2 et plus, ou nouvelle tentative) après une exécution réussie réutilisent la même session, après une tentative d’envoi d’un `/done`. Une nouvelle tentative avant toute exécution réussie démarre une nouvelle session. La réutilisation automatique se limite à cet appel du workflow. |

**Règle de prompt d’une session continue :** à la *première* exécution, le prompt du modèle est envoyé. Après un
appel réussi, aux exécutions suivantes, ce prompt est **remplacé** par la sortie brute de l’étape la plus récente : la
session détient déjà tout le contexte et n’a besoin que du dernier signal pour réagir. Cela permet à
une boucle générateur/testeur de tourner sans renvoyer toute la spécification à chaque itération.

Chaque étape possède son ID de session. Dans une boucle, `developer` et `tester` accumulent des historiques indépendants. Le nom de session
généré a la forme `wf-<sanitized-workflow-name>-<step-name>-runN` (noms du workflow et de l’étape réduits à l’ASCII
alphanumérique et `-` ; N est réservé dans le répertoire de sessions partagé). Le workflow ne retient ces noms que pour cet
appel et ne les réutilise pas lors d’une exécution ultérieure. Cela ne supprime pas leurs fichiers de session ni n’annule
les changements sur le système de fichiers.

## Budget de coût (`max_cost`)

`max_cost` est une limite stricte en USD sur ce que dépense une exécution du workflow. Dès que le coût de l’exécution l’atteint, aucune étape
n’envoie plus de requête au modèle. Cela couvre les étapes séquentielles et parallèles, les nouvelles tentatives, les boucles et tout ce qu’une
étape démarre, comme les agents délégués, la compression de l’historique et les workflows imbriqués. Une requête déjà en cours se termine :
l’exécution peut donc dépasser la limite d’au plus une requête par processus en cours à ce moment-là.

Fixez un montant positif en USD avant toute table `[[steps]]`, par exemple :

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

Sans `max_cost`, le workflow n’a pas de limite. `--dry-run` affiche le montant configuré.

Une exécution arrêtée sort avec un code non nul. Une étape arrêtée par la limite n’est pas retentée. Une exécution dont la dernière requête tombe
exactement sur la limite se termine normalement.

Une requête à un modèle sans prix connu compte pour `0` et ne rapproche donc pas l’exécution de la limite. Le rapport de l’exécution
porte alors `unpriced: true`.

Pour compter la dépense entre processus, le workflow tient un registre : un fichier privé dans un répertoire temporaire, supprimé à la fin de
l’exécution. Chaque processus d’étape ajoute une ligne par réponse du modèle. Le coût qu’un plugin déclare compte aussi, mais la limite n’arrête
pas les requêtes propres au plugin. Voir [Variables d’environnement](../reference/04-environment-variables.fr.md) pour les variables qui
transmettent le registre aux étapes, et la [Référence de configuration](../reference/03-config-reference.fr.md) pour les champs de dépense de
session.

## Nouvelles tentatives et délais

- `retries = N` : jusqu’à N tentatives en plus en cas d’échec (défaut 0, soit une tentative).
- Une étape « échoue » quand le sous-processus sort avec un code non nul **ou** ne produit aucune sortie d’assistant.
- `timeout = S` : secondes avant l’arrêt du sous-processus (défaut 0, sans délai). Un délai dépassé compte comme un échec pour
  la logique de nouvelle tentative.
- Toutes les tentatives épuisées → le workflow sort avec un code non nul et `step '<name>' failed after <N> attempts: <reason>`, où
  `<reason>` est l’échec de la dernière tentative, par exemple `failed exit code Some(1) (attempt N/N)`, `timed out after Ss (attempt
  N/N)`, `produced no assistant output (attempt N/N)`, ou une erreur de lancement nommant l’exécutable en échec.

Pour borner chaque tentative, mettez ces champs sur une étape séquentielle avant la table suivante (remplacez les valeurs existantes) :

```toml
timeout = 300
retries = 1
workdir = "."
```

Les espaces réservés des prompts et l’expansion de `<context>` s’exécutent dans l’orchestrateur avant le démarrage de l’enfant ; définir `workdir` change
le répertoire du processus enfant, pas le répertoire de base de cette expansion initiale.

## Exemple complet

Enregistrez cette boucle générateur/testeur dans `gan.toml` ; elle construit, relit et note :

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

Lancez-la :

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### Déploiement → agrégation (entre modèles)

Enregistrez ceci dans `fanout.toml` pour faire la même tâche sur trois modèles en parallèle, tolérer un échec, puis laisser un
agrégateur choisir et synthétiser la meilleure réponse. Chaque branche est une sous-étape nommée avec son `model`. Une
copie prête à l’emploi se trouve à [`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml).

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}` (le nom du bloc) se développe en les sorties des trois branches jointes sous des en-têtes `── opus ──`, `── gpt ──`, `── gemini
──` ; ou référencez chaque branche directement par `{{opus}}` / `{{gpt}}` / `{{gemini}}`. Lancez-le :

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## Sortie de progression (stderr)

Toute la progression va sur **stderr**. Le rendu exact dépend de la nature de stderr, terminal ou non :

- **Interactif (stderr est un TTY) :** chaque étape ouvre un cadre `╭ <name>` et, pendant son exécution, un indicateur en direct montre le
  dernier événement du flux plus un cumul estompé (durée · coût · ⚒outils). À la fin de l’étape, l’indicateur
  disparaît et le cadre se ferme par `╰ ✓ <name>  …stats`.
- **Par pipe ou redirigé :** pas d’indicateur : les événements sont affichés à mesure de leur arrivée, derrière un rail `│ `. Vous voyez
  `ToolUse` (`▸ tool · server` avec les paramètres), `Skill`, `Status`, `McpNotification`, `Retry` et `Error`. Le texte de l’assistant,
  la réflexion et les événements de coût n’y sont pas affichés ; les appels d’outils en échec apparaissent dans le compte `⚒N ✗F` des statistiques
  par étape et totales.

Une exécution abrégée ressemble à ceci, sans couleur ni colonne comptable :

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- Les sous-étapes parallèles n’affichent aucun événement en direct ; chacune imprime une ligne de résultat quand le bloc se termine.
- L’en-tête est `workflow · <name>` ; le pied réel comprend la durée, la comptabilité agrégée, les tokens et les comptes d’outils.
- Dans une boucle, le titre du cadre porte un suffixe `[i/max] <loop-name>`.
- Une tentative en échec se ferme par `╰ ✗ <name>  <reason>` au lieu de `╰ ✓ …`.
- Le glyphe `⚒N` est le nombre d’appels d’outils ; en cas d’échecs, il devient `⚒N ✗F` (F = appels en échec).

**D’où viennent les chiffres.** Les statistiques viennent du flux JSONL émis par `octomind run --format jsonl` : coût,
totaux de tokens et suivi des outils par événement. Les `cost`, `input_tokens` et `output_tokens` par étape viennent de la charge de
l’événement `cost`, et le **total de tokens montré est `session_tokens`** (le total de session rapporté par l’exécution), *pas*
`input + output`. Les outils sont comptés en direct : `⚒N` augmente à chaque événement `ToolUse` et `✗F` à chaque
`ToolResult` en échec. La durée est le temps réel du sous-processus. Le pied additionne la durée, le coût, les tokens et les comptes
d’outils de toutes les étapes.

> **Les étapes à session continue rapportent des écarts par appel.** Le sous-processus d’une étape `session = "continue"` rapporte des coûts et tokens *cumulés* de session à chaque reprise (itération de boucle ou nouvelle tentative). Octomind retranche ce que la session de l’étape avait déjà rapporté, pour que la ligne par étape et le total du pied évitent de recompter une dépense déjà rapportée ; sans cela, une boucle de N itérations surcompterait le coût d’environ N fois (de façon cumulative). Les étapes à session neuve et les étapes parallèles ouvrent une nouvelle session à chaque appel et sont rapportées telles quelles.

## Sortie lisible par machine : format JSONL

Une exécution simple n’écrit rien sur stdout : elle est faite pour être suivie sur stderr. Pour exploiter le résultat d’un workflow
par programme, passez `--format jsonl` :

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

stdout transporte alors du JSON délimité par des sauts de ligne :

- Les étapes séquentielles émettent un événement `assistant` à leur fin :
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`. Pour une dernière étape séquentielle, son
  événement `assistant` est le résultat final. Si l’exécution se termine sur un bloc parallèle, le dernier événement ne contient que la dernière
  sortie de sous-étape ; ajoutez un agrégateur séquentiel pour émettre un résultat combiné. Une fois toutes les branches parallèles rassemblées, un événement
  est émis par sous-étape (identifié par son nom), portant la sortie accumulée de cette sous-étape ; l’agrégat au niveau du bloc
  et la variable de boucle d’un bloc `match` dynamique ne sont pas émis.
- À la réussite du workflow, un unique événement `cost` final avec les totaux agrégés (`session_tokens`,
  `session_cost` et la ventilation entrée/sortie/cache/raisonnement). Son `session_id` est vide : un workflow n’a pas de
  session unique pouvant être reprise.
- Les événements `workflow_report` portent les mêmes totaux et une entrée par étape qui exécute un modèle, dans l’ordre du fichier :
  `{"name", "cost", "tokens", "result"}`. Il en paraît un quand une étape commence ou se termine, toutes les 5 secondes tant que la
  dépense augmente, et un à la fin, quelle que soit l’issue de l’exécution. Le dernier indique aussi la raison (`end_reason` : `finished`,
  `failed`, `cost_limit` ou `canceled`). `result` vaut `pending`, `running`, `ok`, `failed`, `canceled`, `cost_limit` ou `skipped`. Une
  étape exécutée plusieurs fois est additionnée, tentatives échouées comprises. Un coût est toujours un nombre : une requête sans prix
  connu compte pour `0`, et l’événement et l’étape portent alors `unpriced: true`.

Sur SIGTERM ou SIGINT, le workflow arrête ses étapes, imprime l’évènement `workflow_report` puis se termine avec ce signal. Une requête encore en cours au
moment où son étape est arrêtée n’est pas comptée. Un workflow qui échoue avant de démarrer, par exemple sur un fichier invalide, n’imprime aucun
évènement.

La progression par étape va toujours sur stderr dans les deux modes. Pour une vraie exécution, seul `jsonl` produit des événements de résultat sur
stdout. `--format` n’accepte que `plain` (par défaut) et `jsonl`.

## Lancer depuis une session

Vous pouvez lancer un workflow de tap depuis une session de deux façons. Les deux exécutent `octomind workflow <name> --format jsonl` avec votre
saisie sur stdin et l’environnement de la session, et renvoient le texte `assistant` de la dernière étape.

- `/workflow` liste les workflows de taps installés, et `/workflow <name>` affiche la définition de l’un d’eux. `/workflow <name> <input…>`
  le lance, et la commande ne rend la main qu’à la fin. Tout ce qui suit le nom est la saisie, telle quelle.
- L’outil `tap` : `tap(action="workflow", name="<name>", input="…")` le lance en exécution de tap en arrière-plan et injecte le
  résultat dans la boîte de réception de la session comme une réponse d’agent ; `tap(action="workflow")` sans nom les liste ;
  `tap(action="stop", session=<id>)` en tue un en cours. Voir [Outils MCP](07-mcp-tools.fr.md#outil-tap--lancer-des-agents-depuis-des-taps).

Seuls les workflows de taps se résolvent par nom ici ; les chemins TOML locaux sont réservés à la CLI.

## Vérifier le plan d’exécution

`octomind workflow myflow.toml --dry-run` valide le fichier, résout le graphe d’exécution et affiche le plan sur
**stdout**. (Ce plan est la seule sortie stdout d’une exécution *par défaut* ; `--format jsonl` diffuse en plus les événements
`assistant` par étape et `cost` ; voir ci-dessus.) Il ne lance aucun processus `octomind run` et ne lit jamais stdin (la validation a lieu
avant l’étape stdin, et `--dry-run` rend la main aussitôt après). Utilisez-le pour vérifier un workflow avant de payer des
tokens.

```bash
octomind workflow myflow.toml --dry-run
```

## Bonnes pratiques

1. **Gardez des prompts ciblés.** Chaque étape a sa propre session : n’entassez pas une tâche à plusieurs phases dans une étape.
2. **Utilisez `session = "continue"` pour les boucles d’affinage.** Le remplacement du prompt par la sortie de l’étape précédente est ce qui fait
   fonctionner une boucle générateur/testeur.
3. **Réglez `max_iterations`** pour borner les itérations ; utilisez `max_cost` et les délais par étape en contrôles supplémentaires.
4. **Réglez `timeout`** quand une étape peut se bloquer sur une dépendance externe.
5. **`--dry-run` avant chaque changement** pour attraper les variables non résolues et les fautes de frappe.
6. **Choisissez les modèles d’étapes à dessein** en ne réglant `model` que là où une étape doit remplacer son rôle résolu.
7. **Surveillez les totaux.** Si un workflow coûte plus que prévu, les statistiques par étape sur
   stderr montrent laquelle.
8. **Gardez les nœuds de graphe au premier niveau.** Composez les blocs parallèles, boucles et conditionnels existants avec des arêtes au lieu d’imbriquer
   profondément la syntaxe.

## Hors périmètre

Volontairement non pris en charge (utilisez la composition shell ou appelez `octomind run` directement) :

- l’injection de variables en CLI par `--var key=value` (stdin est la seule entrée)
- des définitions de workflows dans `default.toml` (fichier externe seulement)
- la réutilisation automatique des noms de sessions de workflow d’un appel à l’autre
- un champ d’artefact de workflow dédié (une étape peut toujours écrire des fichiers avec ses outils)

## Questions fréquentes

**Pourquoi stdout est-il vide ?** Utilisez `--format jsonl`. Pour capturer les deux canaux séparément :

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**Pourquoi une variable échoue-t-elle dans un graphe ?** Le producteur doit s’exécuter sur la route choisie avant le consommateur. L’ordre du fichier
seul ne garantit pas la disponibilité en mode graphe.

**Pourquoi la boucle s’est-elle arrêtée sans succès ?** Atteindre `max_iterations` émet un avertissement et garde les dernières sorties. Rendez
le marqueur de sortie explicite dans le prompt de l’évaluateur et examinez son verdict.

**Pourquoi dry-run a-t-il réussi et l’exécution échoué ?** Dry-run vérifie la structure ; il n’exécute pas les rôles, ne contrôle pas les identifiants et ne
vérifie pas que le `workdir` d’une étape existe. Il peut récupérer un workflow de tap nommé pour le résoudre.

## Validation

Contrôles préalables (tous bloquants avant toute étape) :

- Le fichier existe et est du TOML valide.
- Les noms d’étapes sont uniques dans tout le fichier.
- `'input'` est réservé (une étape ne peut pas s’appeler `input`).
- Chaque `{{var}}` référence `input`, un espace réservé intégré (`{{DATE}}`, `{{CWD}}`, `{{CONTEXT}}`, `{{GIT_STATUS}}`,
  …) ou une sortie déclarée. Les workflows ordonnés exigent le producteur plus tôt dans l’ordre de déclaration ; les workflows en graphe échouent à
  l’exécution si la route choisie atteint un consommateur avant que ce producteur ait tourné.
- Une étape `parallel` statique a au moins 2 sous-étapes ; `loop` a au moins 1 sous-étape + `exit_when` ; `conditional` a `condition`
  et au moins `on_match` ou `on_no_match`.
- Les regex de `matches` compilent.
- `model`, s’il est indiqué sur une étape, n’est pas une chaîne vide.
- `max_cost`, s’il est défini, est un nombre fini positif.
- Le mode graphe exige `entry`, `max_transitions >= 1` et au moins une arête. Chaque cible d’arête doit exister ou être `$end` ;
  chaque nœud doit être atteignable et avoir exactement une dernière route inconditionnelle ; au moins une route vers `$end` doit être
  atteignable.
- `count` n’apparaît que sur des sous-étapes parallèles et vaut au moins 2.
- `min_success`, s’il est défini, est entre 1 et le nombre total de répliques du bloc ; `max_parallel`, s’il est défini, est ≥ 1.
- `max_iterations` est ≥ 1.
- Un bloc parallèle avec `match` (dynamique) : `source` nomme une sortie disponible, la regex compile, il a **exactement
  une** sous-étape et son modèle n’utilise pas `count`. `min_success` (s’il est défini) est ≥ 1.

## Références du code source

- [CLI](../../src/commands/workflow.rs)
- [Champs TOML des workflows](../../src/workflow/schema.rs)
- [Validation](../../src/workflow/validate.rs)
- [Routage, sessions et comptabilité](../../src/workflow/run.rs)
- [Processus enfants et environnement](../../src/workflow/proc.rs)

## Voir aussi

- [Commandes et agents](10-commands-and-layers.fr.md)
- [Sortie structurée](11-structured-output.fr.md)
- [Garde-fous](18-guardrails.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
