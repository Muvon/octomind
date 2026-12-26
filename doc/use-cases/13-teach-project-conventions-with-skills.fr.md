# Appliquer les conventions du projet sans les répéter à chaque session

Regroupez les conventions du projet en instructions permanentes, compétences réutilisables et contrôles exécutables, pour chaque session concernée.

## Le problème

Vous corrigez sans cesse les mêmes changements : des noms de fonctions utilitaires au mauvais style, du code métier qui importe des bibliothèques de transport,
et un agent qui déclare terminée une implémentation plausible. Répéter les règles dans chaque prompt prend du temps et laisse encore
des trous. Il vous faut des instructions de projet permanentes, une compétence qui s’active pour le travail concerné et un contrôle exécutable.

## Ce que vous allez mettre en place

- Les [instructions de projet `AGENTS.md`](../usage/03-configuration.fr.md), chargées au démarrage de la session.
- Une [compétence rattachée à un espace de noms, avec des règles d’activation sur le contenu](../usage/15-skills.fr.md).
- Un [tap local](../integration/04-tap-system.fr.md) (un dossier d’agents et de compétences qu’Octomind charge) contenant la compétence
  et son validateur, un script qui vérifie le résultat.
- [L’inspection et la bascule avec `/skill`](../reference/02-session-commands.fr.md).
- Un [serveur MCP](../usage/07-mcp-tools.fr.md) configuré explicitement pour lire des fichiers et lancer des commandes.

## Prérequis

Utilisez macOS ou Linux, un shell Unix et Python 3.11 ou plus récent :

```bash
octomind --version
octomind login
python3 --version
```

Installez Octofs avec ses [instructions d’installation](https://github.com/muvon/octofs#installation).
Vérifiez l’exécutable et exportez son chemin découvert pour la valeur de configuration `{{ENV:TUTORIAL_OCTOFS}}` :

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

Aucun paquet de compétences distant n’est nécessaire. Vous rédigez ci-dessous le tap local et sa compétence.

## Étapes

### 1. Créer le projet et ses instructions permanentes

L’exemple a une fonction d’étiquette client qui conserve à tort les espaces autour. La limite du projet
est simple : `domain.py` contient des fonctions pures, et les noms suivent snake_case.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Écrire une définition exécutable des conventions

Ce contrôle inspecte chaque nom de fonction et de paramètre, refuse les imports dans le module métier et vérifie le comportement de l’étiquette
client. Il vérifie le fichier obtenu, une réponse finale bien rédigée ne peut donc pas le satisfaire à elle seule.

La première exécution doit échouer parce que `customer_label("  Ada  ")` renvoie les espaces autour.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. Rédiger la compétence et sa règle d’activation

Enregistrez `project-tap/agents/conventions/skills/customer-domain/SKILL.md` avec exactement le contenu ci-dessous.
Le répertoire et le nom du frontmatter doivent concorder. `name` et `description` sont tous deux obligatoires.

Le chemin de la compétence le lie à l’espace de noms `conventions`, qui correspond au nom du rôle local que vous créerez.
Omettez `domains:` dans la compétence de tap. Les deux vérifications d’une même ligne de règle sont combinées par ET :
`domain.py` doit exister et la nouvelle demande de l’utilisateur doit contenir le mot `customer`. Des lignes de règles séparées seraient combinées par OU.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

Vérifiez que vous avez enregistré un fichier non vide au chemin de découverte :

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. Ajouter le validateur de la compétence dans le tap

Enregistrez le script avec la commande ci-dessous. Les validateurs de compétences reçoivent `assistant` en premier argument et le texte final
de l’assistant sur stdin. Ce validateur consomme ce texte, puis vérifie le projet réel.

Quand il quitte avec un code non nul et écrit une erreur sur stderr (ou sur stdout, si stderr est vide), Octomind renvoie ce texte à
l’agent pour qu’il corrige. La sortie 0 réinitialise le compteur d’échecs de la compétence. `skill-validation.json` montre quel contrôle a tourné.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. Activer l’activation et la validation automatiques

Enregistrez `.octomind-config/90-conventions.toml`. Cette table `[skills]` complète active les deux mécanismes avec un délai de script
de 60 secondes et un plafond de trois échecs par compétence. Le champ de délai d’activation est réservé ; la règle fichier/contenu
montrée est évaluée dans le processus.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

Enregistrez `project-tap` comme tap local sous le nom `tutorial/conventions`. Octomind n’exécute aujourd’hui les validateurs que pour les
compétences des taps. Le même script sous `.agents/skills` ne serait pas lancé.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. Vérifier l’activation automatique et faire la réparation

Envoyez la demande en un seul message. L’activation automatique exige au moins huit caractères non blancs, et cette règle
exige le mot `customer`. Quand la compétence s’active, ses instructions sont ajoutées au contexte du modèle.

Après la réponse, `/skill` doit montrer `customer-domain` comme active. Cherchez la sortie de l’outil de contrôle des conventions,
puis examinez le résultat enregistré du validateur sous « Vérifier que ça marche ».

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. Vérifier l’activation manuelle dans une session neuve

Redémarrez le rôle. Les instructions `AGENTS.md` du projet se chargent indépendamment de l’activation des compétences.

```bash
octomind run conventions
```

Avant d’envoyer une tâche, activez la compétence exacte, puis listez-la. L’activation manuelle n’évalue pas les règles. Dans la session `conventions`, utilisez le nom nu pour activer la compétence avec son validateur.
Retaper exactement la même bascule la désactive. Lister avec `/skill` ne bascule rien.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## Vérifier que ça marche

Lancez le contrôle indépendant et examinez l’enregistrement écrit par le validateur de la compétence. Attendez `CONVENTIONS PASS` et
un `exit_code` enregistré à `0`. L’entrée active de `/skill` prouve le chargement ; le fichier JSON prouve que le script a tourné.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variantes

- Pour des compétences d’instructions seules, utilisez `.agents/skills/customer-domain/SKILL.md` et omettez le validateur. Les compétences de projet
  gèrent l’activation automatique avec `domains: conventions` dans leur frontmatter ; la recherche automatique de validateur
  exige toujours un tap.
- Préchargez la compétence enregistrée avec `OCTOMIND_SKILLS=customer-domain octomind run conventions`. Cela saute les règles
  d’activation et utilise des noms de compétences exacts séparés par des virgules.
- Remplacez la vérification de contenu par `content(review)` pour activer sur les demandes de revue, ou ajoutez une seconde ligne de règle pour
  un autre déclencheur. Gardez la compétence de tap sous l’espace de noms du rôle (le tag avant tout `:`).

## Dépannage

**La compétence est listée mais ne s’active jamais.** Vérifiez son répertoire propriétaire, la règle et la concordance du nom de répertoire et de frontmatter.
Redémarrez après avoir ajouté la compétence. L’activation automatique ignore les messages de moins de huit caractères non blancs,
comme « ok ».

**Le validateur ne tourne jamais.** Gardez `validate` dans le tap enregistré, activez `auto_validation` et rendez le script
exécutable. `/loglevel debug` montre les erreurs de lancement et de délai ; ces erreurs ne génèrent pas elles-mêmes de retour de réparation.

**L’agent cesse de recevoir des corrections.** Après trois échecs enregistrés, le validateur de compétence de cet exemple cesse de
réessayer. Corrigez le problème de fond et démarrez une nouvelle session. Une sortie non nulle sans sortie capturée ne produit aucun retour.

**Un autre corps de compétence se charge.** Les taps l’emportent sur les répertoires de compétences du projet et globaux à nom de frontmatter égal. Utilisez un nom de
compétence unique et identique à son répertoire. Les métadonnées `allowed-tools` n’accorderaient pas de permissions MCP.

## Voir aussi

- [Configuration et instructions de projet](../usage/03-configuration.fr.md)
- [Compétences](../usage/15-skills.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Outils MCP](../usage/07-mcp-tools.fr.md)
