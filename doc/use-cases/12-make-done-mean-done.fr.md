# Vérifier le résultat avant d’accepter « terminé »

Mettez en place la revue d’achèvement et des contrôles exécutables pour que « terminé » signifie que le changement demandé fonctionne vraiment avant d’accepter le
résultat de l’agent.

## Le problème

Vous demandez à un agent de corriger un bug, recevez un message d’achèvement, puis lancez vous-même les tests et découvrez que le bug est
toujours là. Les tâches longues compliquent la chose : l’agent perd de vue des exigences ou manque des échecs dans un gros
journal. Il vous faut une revue d’achèvement rattachée à votre demande et un lanceur de tests qui vérifie les vrais fichiers.

## Ce que vous allez mettre en place

- Le contrôle d’achèvement, le gestionnaire de plan et la condensation des résultats d’outils trop grands en texte brut, que le plugin Besydr
  fournit. Une nouvelle configuration liste le plugin par défaut ; voir [Superviseur](../usage/14-supervisor.fr.md) et
  [les mécanismes de Besydr](https://besydr.com/docs/mechanics).
- Un [validateur de garde-fou après le tour](../usage/18-guardrails.fr.md) qui lance la suite de tests.
- Un [rôle local](../usage/06-roles.fr.md) avec un [serveur MCP](../usage/07-mcp-tools.fr.md) configuré explicitement.

## Prérequis

Utilisez macOS ou Linux, un shell Unix et Python 3.11 ou plus récent. Vérifiez le binaire installé, la connexion et Python :

```bash
octomind --version
octomind login
python3 --version
```

Installez Octofs en suivant ses [propres instructions d’installation](https://github.com/muvon/octofs#installation).
Il fournit les outils `shell` et `view` utilisés ici. Vérifiez l’exécutable et gardez son chemin découvert dans
l’environnement ; la configuration MCP utilise `{{ENV:TUTORIAL_OCTOFS}}` pour lire cette valeur fournie par l’utilisateur.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## Étapes

### 1. Créer un projet en échec

L’application doit joindre un prénom et un nom par une espace. Son implémentation initiale oublie cette espace.
La suite de tests contient un cas avec nom complet et un cas avec un seul nom. Vous autoriserez l’agent à modifier
l’application en préservant ces assertions.

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Vérifier que Besydr est connecté

Octomind n’a plus de superviseur intégré : le plugin Besydr fait le contrôle d’achèvement, le gestionnaire de plan et la
condensation. Une nouvelle configuration le liste, rien ici ne l’active donc. Générez une configuration séparée, en conservant
votre connexion normale, et vérifiez qu’elle liste le plugin :

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

L’entrée `besydr` ne doit pas avoir `enabled = false`. Quand le programme `besydr` n’est pas installé, Octomind le télécharge à la
première utilisation. Besydr lit la clé OctoHub que stocke `octomind login`, vous ne définissez donc aucune clé.

Dans le fichier de configuration de Besydr, le contrôle d’achèvement (`[gate]`), le gestionnaire de plan (`[plan]`) et la condensation
(`[condense]`) sont activés par défaut ; voir [la configuration de Besydr](https://besydr.com/docs/configuration). Besydr conserve aussi
par défaut des leçons des sessions ; mettez-y `[learning] enabled = false` si vous voulez que cet exercice reste hors de
votre stock de leçons.

Enregistrez `.octomind-config/90-completion.toml`. Les tables complètes ci-dessous fusionnent avec les valeurs par défaut générées.
Ce rôle n’utilise explicitement que le serveur Octofs installé ; aucun tap de développement ni installation de serveur supplémentaire n’est nécessaire.

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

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

### 3. Ajouter le lanceur de tests indépendant après le tour

Le validateur consomme sa charge JSON, lance la vraie suite de tests et enregistre le code de sortie et la sortie.
En cas d’échec, il renvoie un stdout non vide et quitte avec un code non nul pour qu’Octomind mette en file un message `<validation>`.
Un validateur inconditionnel évite de confondre une tentative d’appel shell avec une exécution de tests réussie.

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

Enregistrez `.agents/guardrails.toml`. Ce validateur est indépendant de `[skills].auto_validation` et tourne après chaque
tour d’assistant pour le rôle exact `completion`.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. Prouver que le validateur attrape le bug initial

Appelez directement l’exécutable avec un objet JSON vide ; ce script-ci n’a besoin d’aucun champ de la charge.
Il doit afficher le retour d’échec et renvoyer le code 1. Le JSON enregistré doit contenir un `exit_code` non nul.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. Donner à l’agent un contrat d’achèvement observable

Démarrez le rôle configuré, puis examinez la surface d’outils. Le contrôle d’achèvement de Besydr compare les annonces d’achèvement éligibles
à votre demande et aux preuves enregistrées. Il peut renvoyer l’agent au travail avec une liste de manques ou laisser le tour
non vérifié. Il ne promet pas que chaque phrase d’achèvement rédigée par le modèle implique une suite réussie.

```bash
octomind run completion
```

Envoyez les trois lignes de prose ci-dessous comme une seule demande. L’outil shell peut modifier ce fichier ; aucun outil d’édition n’est requis.
Utilisez `/plan` après la réponse pour voir le plan que tient Besydr, et `/info` pour les lignes de Besydr. Une petite réparation peut
légitimement n’avoir aucun plan. `/plan` affiche le plan ; elle n’en crée pas.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. Examiner le contrôle enregistré avant d’accepter l’achèvement

Attendez la fin du tour. Le validateur de garde-fou tourne après le dernier message de l’assistant et met en file le retour d’échec
pour une demande ultérieure ; il ne transforme pas de façon synchrone le verdict du contrôle d’achèvement en verdict de suite de tests.
Si le résultat enregistré échoue, demandez explicitement à l’agent de le traiter.

Le contrôle d’achèvement vaut ce que vaut son modèle et n’est pas une revue de code. Votre exigence de test explicite et le validateur
établissent l’exigence d’exécution plus forte pour cet exercice.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. Essayer un résultat de diagnostic plus grand

Créez un journal avec des lignes d’état répétées et un marqueur d’échec. Cet exemple dépasse largement le seuil de condensation par défaut
de Besydr, 5 000 tokens estimés, tout en restant sous le plafond strict par défaut des résultats d’outils.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Demandez la sortie complète pour que Besydr ait un candidat à condenser. La condensation exige un agent capable de lire des fichiers (ce rôle
a `view`) : Besydr enregistre d’abord l’original complet et nomme son chemin dans le résultat raccourci. Il garde les lignes nécessaires
mot pour mot. Il peut tout garder ; un candidat ne garantit pas que la sortie sera raccourcie.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## Vérifier que ça marche

Lancez vous-même la suite et examinez le résultat indépendant du validateur. Attendez la réussite des deux tests et un
`exit_code` enregistré égal à `0`. Une réponse correcte à la demande de diagnostic identifie `worker-17`.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variantes

- Pour un travail dépendant, demandez une implémentation, une mise à jour de compatibilité et une vérification avec des conditions d’acceptation
  distinctes. Besydr décide si un plan est utile ; examinez-le avec `/plan` entre les demandes.
- Changez `condense.tokens_threshold` ou `condense.adaptive` dans le fichier de configuration de Besydr, puis redémarrez le serveur de Besydr
  pour qu’il lise le fichier.
- En CI, passez le prompt de réparation à `octomind run completion --format plain`, puis lancez `python3 -m unittest -v`
  à l’étape CI suivante. Utilisez le code de sortie du processus de test comme signal d’acceptation.

## Dépannage

**L’agent dit que c’est fini mais la validation échoue.** Lisez `validation.json` et renvoyez son échec comme demande suivante.
Les nouvelles tentatives du contrôle d’achèvement sont bornées (au plus 3 contrôles par tour), et le retour après le tour ne
retire pas la réponse affichée. Gardez le test indépendant.

**Aucun plan n’apparaît.** La planification est exceptionnelle et appartient à Besydr. Une réparation à deux tests peut se passer de plan. Cherchez dans `/info` les
lignes de Besydr et `[plan] enabled` dans sa configuration au lieu d’inventer une commande slash de création de plan.

**Rien n’est condensé.** Vérifiez `condense.tokens_threshold` dans la configuration de Besydr (défaut `5000`), la taille réelle
du résultat et la disponibilité de `view`. Seuls les résultats éligibles en texte brut sont réduits. Un appel au condenseur échoué ou la décision de
garder tout le résultat le laisse intact.

**Le validateur ne tourne jamais.** Vérifiez le nom du rôle, le répertoire de travail du projet et le bit exécutable. Utilisez
`/loglevel debug` pour les erreurs de lancement. Les échecs d’analyse des garde-fous écartent les règles rédigées ; une validation réussie de la configuration
principale ne valide pas `.agents/guardrails.toml`.

## Voir aussi

- [Superviseur](../usage/14-supervisor.fr.md)
- [Mécanismes de Besydr](https://besydr.com/docs/mechanics)
- [Garde-fous](../usage/18-guardrails.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Outils MCP](../usage/07-mcp-tools.fr.md)
