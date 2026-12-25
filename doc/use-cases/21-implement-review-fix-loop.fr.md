# Corriger un changement jusqu’à ce qu’il passe la revue

Construisez une boucle finie d’implémentation, de revue indépendante et de correction qui continue jusqu’à ce que le changement passe
la revue.

## Le problème

Vous demandez à un agent d’implémenter un changement, puis découvrez à la revue des cas manquants et devez recopier les retours dans un autre
prompt. Une seconde correction peut introduire un nouveau défaut. Vous voulez que l’implémentation, les revues indépendantes et les passes de correction
suivent un trajet explicite avec un point d’arrêt fini.

## Ce que vous allez mettre en place

- [Des workflows en graphe](../usage/09-workflows.fr.md) avec des arêtes conditionnelles et `max_transitions`.
- [Des rôles séparés](../usage/06-roles.fr.md) pour modifier et relire les mêmes fichiers.
- [Des outils MCP externes](../usage/07-mcp-tools.fr.md) fournis par Octofs.
- [La sortie JSONL](../usage/11-structured-output.fr.md) pour examiner chaque verdict.

## Prérequis

Utilisez Bash sous macOS ou Linux. Installez Python 3 et
[Octofs avec son propre guide d’installation](https://github.com/Muvon/octofs#installation).
Octofs fournit les outils de système de fichiers et de shell ; Octomind ne les livre pas comme outils intégrés.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

La vérification de connexion doit afficher `already signed in` ; sinon, terminez son flux dans le navigateur. Le workflow utilise
`octohub:auto`. Faites cet exercice dans un nouveau répertoire : les étapes d’implémentation et de correction y écriront un module Python.

## Étapes

### 1. Créer l’exercice et identifier l’exécutable Octofs

La commande du serveur utilisera une variable d’environnement obligatoire. Ceci résout votre exécutable installé sans supposer
de chemin d’installation. Gardez ce terminal ouvert pour les commandes suivantes :

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. Enregistrer le serveur et deux rôles

Enregistrez cet ajout de configuration complet sous `~/.local/share/octomind/config/tutorial-review-loop.toml` sous macOS/Linux.
Si vous remplacez le chemin de données ou de configuration, enregistrez-le plutôt à côté de votre configuration de base active.
L’argument `mcp` est le [point d’entrée stdio documenté d’Octofs](https://github.com/Muvon/octofs#quick-start).

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. Enregistrer les tests de comportement

Enregistrez `test_slug.py` dans `review-loop-demo/`. L’implémentation doit mettre les lettres ASCII en minuscules, remplacer chaque suite de
caractères qui ne sont pas des alphanumériques ASCII par un trait d’union, et retirer les traits d’union de début et de fin.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. Enregistrer le graphe borné

Enregistrez `review-loop.toml` dans `review-loop-demo/`. Chaque feuille utilise une session neuve. Les relecteurs lisent l’arbre de travail actuel
à chaque visite, une correction est donc visible sans dépendre d’un résumé d’implémentation antérieur.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. Valider les trajets et examiner l’accès aux outils

Les arêtes (les trajets entre étapes) partant d’une étape sont testées dans l’ordre du fichier. La première qui correspond gagne ; la dernière arête
inconditionnelle est son repli obligatoire.
Sans `when.output`, la correspondance examine le nœud qui vient de se terminer, ici `verdict`.

Le `(?m)^PASS\s*$` du modèle correspond à une ligne `PASS` seule n’importe où dans la réponse, y compris dans un refus plus long.
Il est sensible à la casse et ne comprend pas le sens du verdict. C’est pourquoi le prompt de l’évaluateur interdit une ligne `PASS`
en cas de refus. Si vous indiquez à la fois `contains` et `matches`, l’un ou l’autre peut choisir l’arête ; ils ne sont pas combinés par ET.

Vérifiez que le plan montre le mode graphe, l’entrée `implement`, la sortie conditionnelle et le repli vers `fix` :

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

Examinez les outils actifs. Pour `tutorial-fs`, le relecteur ne doit voir que `view` ; puis quittez la session d’inspection :

```text
/mcp full
/exit
```

### 6. Lancer le cycle d’implémentation et de revue

Le compteur mesure les exécutions de nœuds de premier niveau, visites répétées comprises. Une première passe réussie coûte trois
visites : `implement`, `reviews`, `verdict`. Chaque cycle de correction en ajoute trois. Les relecteurs parallèles comptent pour un nœud
du graphe, bien que chacun fasse ses propres appels au modèle. L’épuisement termine par une erreur ; ce n’est pas une revue acceptée.

Lancez depuis `review-loop-demo/` pour que chaque enfant voie les mêmes fichiers. Le seuil de coût est contrôlé après le travail terminé,
pas comme un plafond strict sur les requêtes en cours :

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## Vérifier que ça marche

Lancez les vérifications indépendantes. Attendez quatre tests réussis et `OK` ; examinez ensuite la dernière réponse de l’évaluateur. La vérification
exacte de `PASS` ci-dessous est plus stricte que la regex multiligne du modèle de workflow.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## Variantes

- **Exiger un verdict qui soit toute la réponse.** Remplacez le motif de l’arête par `\APASS\s*\z`, codé en chaîne littérale TOML
  comme `'\APASS\s*\z'`. Les ancres absolues des regex Rust empêchent une ligne `PASS` noyée dans un autre texte de correspondre.
- **Autoriser un seul cycle de correction.** Mettez `max_transitions` à `6` : trois nœuds pour la passe initiale et trois pour une correction.
  Le workflow échoue si son sixième nœud route encore vers une autre correction.
- **Utiliser les vérifications de votre dépôt.** Modifiez ensemble les prompts de rôle, de demande et de relecteur, y compris le
  périmètre de modification autorisé et la commande de test exacte. Gardez l’accès aux fichiers des relecteurs séparé des outils de l’éditeur.

## Dépannage

**Le serveur ne démarre pas.** Réexportez `TUTORIAL_OCTOFS_BIN` dans le terminal qui lance le workflow et vérifiez avec
`test -x "$TUTORIAL_OCTOFS_BIN"`. L’espace réservé `{{ENV:TUTORIAL_OCTOFS_BIN}}` doit se résoudre en un chemin d’exécutable non vide.

**Le graphe atteint sa limite.** Lisez les verdicts enregistrés et corrigez le problème récurrent avant de relancer. Augmenter la
limite permet plus de travail mais n’établit aucun progrès. Les fichiers écrits avant l’échec restent dans le répertoire.

**Le graphe accepte un refus contenant PASS.** Utilisez la variante avec regex sur toute la réponse et examinez le verdict complet.
La correspondance est textuelle ; elle ne peut pas déduire que la prose environnante contredit la ligne trouvée.

**L’agent dit que les tests ont réussi mais votre vérification échoue.** Traitez la commande de test locale comme le résultat observable. Examinez
`slug.py` et la sortie des outils ; n’assimilez ni le verdict d’un modèle ni la réussite d’un workflow à l’exécution des tests.

## Voir aussi

- [Workflows](../usage/09-workflows.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Outils MCP](../usage/07-mcp-tools.fr.md)
- [Sortie structurée](../usage/11-structured-output.fr.md)
