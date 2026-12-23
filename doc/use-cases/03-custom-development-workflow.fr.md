# Workflow de développement IA personnalisé

Utilisez ce guide pour construire un workflow de développement personnalisé qui affine une demande, étudie le checkout et implémente une
correction. Il couvre les étapes séquentielles et une boucle de revue bornée pour les utilisateurs qui écrivent des workflows TOML locaux.

## Pour commencer

Utilisez la CLI externe `octomind workflow <file.toml>` pour enchaîner plusieurs invocations `octomind run` indépendantes. Chaque étape
est sa propre session, avec son rôle, son modèle et ses outils. Les sorties passent d’une étape à l’autre par substitution de `{{step_name}}`.

Lancez les fichiers de workflow autonomes depuis le shell avec la sous-commande `workflow`. Dans une session,
`/workflow <name> <input>` exécute un workflow de tap. Voir [Workflows](../usage/09-workflows.fr.md) pour les deux points d’entrée.
Installez et authentifiez Octomind avant de lancer les exemples :

```bash
octomind login
```

> Ce cas d’usage couvre les étapes **séquentielles** et l’étape de **boucle**. Les workflows gèrent aussi les étapes **parallèles** et
> **conditionnelles**, ainsi que le **routage en graphe** (un graphe de flux de contrôle `[[edges]]` borné avec `entry` et
> `max_transitions`) ; voir [Workflows](../usage/09-workflows.fr.md) pour ces sujets, et la référence complète de `retries`,
> `timeout`, `model` et de la substitution de variables.

### Architecture

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## Configurer le workflow

Enregistrez ceci sous `dev.toml` dans votre checkout. Son bloc de contexte lit `AGENTS.md` ; changez ce chemin pour votre
fichier d’instructions de projet si nécessaire. Les tags de rôles se résolvent par les taps configurés, avec `muvon/tap` en repli intégré
(cloné à la première utilisation, avec des mises à jour tentées aux résolutions suivantes). Vous pouvez les remplacer par des tags installés ou des
`[[roles]]` locaux explicitement définis. L’étape d’exécution montre une surcharge de modèle Anthropic et exige `ANTHROPIC_API_KEY`
plus l’accès à ce modèle ; omettez sa ligne `model` pour utiliser le modèle du rôle résolu.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

Les exemples utilisent ces champs optionnels des étapes séquentielles (les valeurs par défaut viennent de `src/workflow/schema.rs`, pas de la configuration globale) :

| Champ | Défaut | Ce qu’il fait |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = session toute neuve ; `"continue"` = reprendre la même session d’une itération de boucle à l’autre |
| `model` | _(défaut du rôle)_ | Surcharge `provider:model` transmise en `--model` ; non vide si elle est définie |
| `timeout` | `0` | Secondes avant que le sous-processus soit tué ; `0` = pas de délai. Un dépassement compte comme un échec |
| `retries` | `0` | Tentatives supplémentaires quand l’étape échoue (total = `retries + 1`) |
| `workdir` | Hérite du cwd du workflow | Répertoire du sous-processus ; les chemins relatifs se résolvent depuis le processus du workflow, pas depuis son fichier TOML |

Une étape **échoue** quand son sous-processus `octomind run` quitte avec un code non nul, ne produit aucune sortie d’assistant ou atteint son `timeout`.
Quand toutes les tentatives sont épuisées, tout le workflow s’arrête et quitte avec un code non nul et `step '<name>' failed after <N>
attempts: <reason>`.

## Lancer et examiner les résultats

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

Le texte d’assistant cumulé de chaque étape est affiché sur stderr, avec la durée, le coût et les tokens. Plusieurs événements d’assistant
d’un sous-processus sont joints par des sauts de ligne. Une exécution de workflow ordinaire laisse stdout vide. Pour capturer
une sortie lisible par machine, lancez :

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

Si `execute` échoue, `results.jsonl` peut tout de même contenir la réponse de `research`. Avec `&&`, `jq` ne tourne qu’après la
réussite du workflow. Le filtre sélectionne la réponse de `execute`.

Le JSONL d’un workflow émet les réponses des étapes terminées avec un nom `step`, suivies d’un événement `cost` agrégé. `--dry-run`
valide et affiche un plan sans lire stdin ni lancer de sessions ; il ne vérifie ni l’accès au fournisseur ni la réussite
de la tâche.

> **Les prompts d’étapes résolvent trois genres de `{{var}}` :** `{{input}}` (stdin), toute sortie antérieure `{{step_name}}` et les
> espaces réservés intégrés (`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …). La validation préalable (`src/workflow/validate.rs`,
> exécutée même avec `--dry-run`) refuse **tout autre** `{{var}}` avant le lancement du workflow. Vous pouvez aussi insérer un fichier avec
> un bloc `<context>path</context>` / `<context>path:start:end</context>`. Voir [Workflows → Substitution de
> variables](../usage/09-workflows.fr.md#substitution-de-variables).

## Ajouter une boucle de validation bornée

Enregistrez cette variante sous `validated-dev.toml` pour ajouter un cycle chercheur/testeur. Les deux sous-étapes gardent une session continue
grâce à `session = "continue"`, chaque itération s’appuie donc sur la précédente au lieu de repartir de zéro :

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

Lancez-le avec :

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

Les sessions continues se comportent ainsi :

- **L’itération 1** lance `research` avec le prompt du modèle (`Gather context for: <refined task>`), puis `tester` avec
  son prompt de modèle.
- **Itération 2 et suivantes** : pour chaque étape à session continue, `octomind` tente d’abord `/done` (au mieux) pour compresser le
  contexte précédent, puis **remplace le prompt du modèle par la sortie brute de l’étape précédente la plus récente**. Au tour 2,
  `research` ne reçoit donc pas de nouveau `Gather context for: …` ; il reçoit le dernier verdict de `tester` et y réagit. De même,
  `tester` réagit à la nouvelle sortie de `research`. La session détient déjà toute la tâche, chaque tour ne lui fournit donc que
  le dernier signal.
- Après chaque itération, `exit_when` est testé. La boucle s’arrête dès que la sortie de `tester` est `READY`, les espaces
  autour étant tolérés. La regex ancrée évite de correspondre à `NOT READY`.

La réutilisation du nom de session continue est **limitée à une seule invocation de `octomind workflow`** : les noms de sessions générés
(`wf-<workflow>-<step>-<uuid>`) sont recréés à chaque exécution ; leur historique persisté n’est pas supprimé automatiquement.
Pour la référence complète de ce comportement, voir [Workflows → Modes de session](../usage/09-workflows.fr.md#modes-de-session).

Atteindre `max_iterations` sans correspondance donne un avertissement et la suite passe à `execute` avec les dernières sorties. C’est une
boucle d’affinage bornée, pas une barrière d’approbation obligatoire. Utilisez le [routage conditionnel ou en graphe](../usage/09-workflows.fr.md#types-détapes)
quand l’implémentation doit dépendre d’un verdict.

## Questions fréquentes

- **Pourquoi stdout est-il vide ?** Les workflows ordinaires affichent sur stderr. Utilisez la commande JSONL ci-dessus pour collecter les sorties.
- **Pourquoi le chercheur a-t-il reçu la réponse du testeur ?** À la réutilisation, une étape à session continue reçoit la sortie de l’étape précédente la plus
  récente au lieu de son modèle d’origine. Chaque étape nommée garde sa conversation ; les étapes n’en partagent pas.
- **Pourquoi une étape a-t-elle répété des modifications de fichiers ?** Les nouvelles tentatives relancent les étapes échouées ; elles n’annulent pas les effets sur le système de fichiers.
  L’exemple autorise une nouvelle tentative pour `execute`, ne l’utilisez donc que si répéter un travail partiel est acceptable.
- **Pourquoi une variable est-elle refusée ?** Les prompts séquentiels peuvent référencer `input`, les sorties terminées et les
  espaces réservés intégrés. `--dry-run` attrape les références vers l’avant indisponibles et les conditions de boucle mal formées avant le début du travail.

## Usage des modèles et surcharges

Octomind a deux usages de modèles : **principal** et **compression**. Les étapes de workflow sont des sous-processus
`octomind run` ordinaires, le `model` optionnel d’une étape ne change donc que le modèle d’usage principal de ce sous-processus ; il
ne crée pas de troisième usage. La valeur livrée par défaut utilise OctoHub par `octomind login`, avec `octohub:auto` pour les deux
usages ; le workflow ci-dessus montre volontairement une surcharge concrète de l’usage principal.

Le nom du modèle d’usage principal d’une étape de workflow est choisi dans cet ordre de priorité (le plus haut gagne) :

1. **`model = "provider:model"` par étape** — le levier le plus simple et le plus direct, montré plus haut. Il ne remplace que le nom
   et préserve tous les paramètres résolus.
2. Le modèle déclaré par la définition du rôle ou de l’agent de tap de l’étape (une simple entrée `[[roles]]`, ou le rôle du manifeste d’un
   agent de tap).
3. Une correspondance scalaire `[taps]` de nom de modèle indexée par le tag de l’agent.
4. La base `[model]` obligatoire.

## Voir aussi

- [Référence des workflows](../usage/09-workflows.fr.md)
- [Revue de code CI/CD](01-ci-cd-code-review.fr.md)
- [Délégation multi-agents](05-multi-agent-delegation.fr.md)
