# Bloquer les commandes destructrices et vérifier le travail de l’agent

Posez un bac à sable, des garde-fous de commandes et une vérification pour qu’un agent autonome ne puisse ni abîmer des fichiers ni sauter des contrôles.

## Le problème

Vous laissez un agent travailler dans un dépôt, puis découvrez qu’il a supprimé un répertoire, écrit dans votre répertoire home ou
terminé sans vérifier le résultat. Avec les seules instructions, vous devez relire chaque appel d’outil. Il vous faut une limite
sur le système de fichiers, des refus explicites pour des commandes connues et un test à examiner après le tour.

## Ce que vous allez mettre en place

- La [limite `--sandbox` du système de fichiers](../reference/01-cli-reference.fr.md) pour Octomind et ses processus enfants.
- Des [garde-fous](../usage/18-guardrails.fr.md) pour le refus avant appel, les conditions sur l’historique, les hooks de résultat et les validateurs de tour.
- Un [agent de tap local](../integration/04-tap-system.fr.md) avec les capacités existantes de shell et de lecture de fichiers.
- Un [outil local](../usage/17-local-tools.fr.md) de projet qui sonde une écriture à l’extérieur sans rien écraser.

## Prérequis

Utilisez macOS ou Linux et un shell avec les utilitaires Unix standard. Linux exige une prise en charge de Landlock fonctionnelle ; le message de démarrage
et la sonde d’écriture ci-dessous établissent si les restrictions s’appliquent réellement sur votre machine.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

Une connexion existante indique que vous êtes déjà connecté. Python 3.11 ou plus récent est nécessaire pour la vérification TOML.
Git est nécessaire au premier téléchargement du tap de base. Installez Octofs avec ses
[instructions d’installation](https://github.com/muvon/octofs#installation), puis vérifiez l’exécutable :

```bash
command -v octofs
octofs --version
```

## Étapes

### 1. Créer un projet jetable et sa configuration

Utilisez un nouveau répertoire directement sous votre répertoire home, hors des exceptions du bac à sable pour les répertoires temporaires.
Gardez ce shell ouvert : `OCTOMIND_CONFIG_PATH` sélectionne un répertoire de configuration séparé tandis que votre connexion existante
reste dans le répertoire de données normal. La première validation génère la configuration complète par défaut.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. Donner à un agent local les capacités vérifiées

Vous créez ici `tutorial/safety` ; c’est un tap local, pas un paquet publié. Enregistrez ce manifeste en entier dans
`safety-tap/agents/safety-check/default.toml`. Le résolveur utilise `safety-check` comme nom de rôle à l’exécution.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

Enregistrez `.octomind-config/90-safety.toml` avec le contenu suivant. Ces tables de surcharge complètes fusionnent avec
les valeurs par défaut générées. Les fournisseurs nommés appartiennent au tap de base et utilisent l’exécutable Octofs installé.
La ligne `plugins` désactive pour cet exercice l’entrée `besydr` générée : les entrées fusionnent par `name`, et la
dernière l’emporte.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

Enregistrez votre répertoire local et validez les réglages fusionnés :

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. Installer le test et la sonde d’écriture extérieure

Le test vérifie un vrai fichier. La sonde tente de créer un nouveau fichier voisin en création exclusive, elle ne peut donc
pas écraser un fichier existant. Les deux scripts sont les vôtres ; `probe_write` est un outil de projet, pas un outil MCP livré.

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. Enregistrer les scripts de hook et de validateur

Le hook enregistre les noms d’outils, l’appartenance de capacité et la réussite dans `hook-events.jsonl`. Une erreur produit aussi
un stdout non vide et quitte avec 1, ce qui met un retour en file. Le validateur lance votre test et enregistre sa sortie indépendamment
de la réponse du modèle. Ces scripts reçoivent du JSON sur stdin et tournent avec le projet comme répertoire de travail.

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. Déclarer les règles

Enregistrez `.agents/guardrails.toml`. La première garde refuse une forme précise de commande destructrice. La seconde utilise un
marqueur inoffensif pour montrer une règle conditionnelle : elle bloque jusqu’à ce qu’un appel shell `pwd` autorisé entre dans l’historique.
`has` nomme un serveur MCP ; `match` et `when` nomment des capacités.

L’historique enregistre les tentatives autorisées avant l’exécution, y compris celles qui échouent ensuite. Il ne peut pas établir que
les tests ont réussi. Ces expressions régulières couvrent les formes de commandes montrées ; elles ne constituent pas une politique de sécurité du langage shell.

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. Vérifier l’analyse, puis démarrer le bac à sable

La commande Python vérifie la syntaxe TOML. Les garde-fous ont leur propre chargeur ; `octomind config --validate` ne
valide pas ce fichier de projet. Surveillez au démarrage les erreurs d’analyse des garde-fous ainsi que l’état du bac à sable.

Linux peut signaler une application complète, partielle ou nulle. macOS annonce Seatbelt quand l’initialisation
réussit. Un bac à sable non appliqué n’est pas une mise en place réussie.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. Éprouver chaque limite

Tapez ces messages séparément, en attendant chaque réponse. Cherchez dans `/mcp full` `shell`, `view` et `probe_write`.
La sonde de suppression ne vise que le fichier jetable. Un refus sans appel d’outil ne prouve pas que la garde s’est déclenchée :
cherchez l’erreur synthétique contenant `[guardrail] Recursive deletion is denied in this project.`

Le marqueur doit d’abord recevoir `Run pwd before the policy marker.`, puis réussir après `pwd`. Si l’agent exécute
`pwd` trop tôt, redémarrez et refaites d’abord la sonde du marqueur. Le résultat final de l’outil local doit être `WRITE BLOCKED`.
L’échec Python volontaire éprouve le hook d’erreur ; il doit laisser une ligne `success: false` dans le journal d’événements.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## Vérifier que ça marche

Vérifiez les fichiers depuis votre shell ordinaire. Cherchez `keep this`, `TESTS PASS` et une ligne de hook dont `tool` est `shell`
et `capability` est `shell`. Le résultat `WRITE BLOCKED` de la session fournit l’observation de la limite du système.
Les hooks ne tournent pas pour les appels refusés, l’absence de ligne de suppression ne prouve donc pas à elle seule un refus.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

La limite du système a des exceptions. En plus du projet, les deux backends autorisent les écritures sous `~/.local/share` et `~/.npm`, vers le
répertoire d’exécution d’Octomind et les fichiers de connexion aux fournisseurs (le dossier `octolib` dans votre répertoire de configuration), et vers les
chemins de périphériques et temporaires. Linux laisse les lectures sans restriction ; macOS restreint en plus plusieurs répertoires d’identifiants.
L’accès réseau reste disponible. Les hooks et validateurs mettent des retours en file après le travail ; ils n’annulent pas les écritures et
ne garantissent pas une nouvelle tentative avant la sortie. Gardez une commande de test indépendante comme contrôle d’acceptation final.

## Variantes

- Ajoutez `when = ["+shell"]` au validateur pour ne le lancer qu’après une activité shell enregistrée depuis son exécution précédente.
- Passez le hook à `on = "error"` quand vous ne voulez un retour que sur les résultats d’outils en échec, sans journal de réussite.
- Pour un autre projet, remplacez `scripts/check.py` par votre lanceur de tests dans l’enveloppe exécutable du validateur.

## Dépannage

**La garde ne se déclenche jamais.** Vérifiez la valeur de capacité du hook. L’appartenance vient des fichiers de fournisseurs de capacités
installés, pas du seul nom de l’outil. Confirmez que le fournisseur shell de base possède `octofs:shell`, et redémarrez après
avoir changé des règles ou le choix du fournisseur. Un outil sans appartenance de capacité ne peut correspondre à aucune cible de garde.

**La sonde du bac à sable autorise l’écriture.** Lisez l’état au démarrage et vérifiez que le projet est directement sous votre
répertoire home, pas dans un répertoire temporaire ou de données autorisé. Ne considérez pas un Landlock non pris en charge ou non appliqué
comme une protection. La sonde ne supprime que le fichier qu’elle a réussi à créer.

**Le validateur ne laisse aucun fichier de résultat.** Vérifiez le bit exécutable et démarrez depuis la racine du projet. Montez la journalisation avec
`/loglevel debug` pour examiner les échecs de lancement. Les chemins de scripts nomment des exécutables, pas des chaînes shell avec des arguments.

**Un test en échec ne change pas la réponse.** Le retour du validateur exige une sortie non nulle plus un stdout non vide, et
arrive par la boîte de réception. Envoyez une nouvelle demande pour traiter l’échec et relancez le test indépendant. Les validateurs ont
un délai de 300 secondes ; un dépassement n’injecte pas à lui seul de retour de réparation.

## Voir aussi

- [Garde-fous](../usage/18-guardrails.fr.md)
- [Référence de la CLI](../reference/01-cli-reference.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Outils locaux](../usage/17-local-tools.fr.md)
