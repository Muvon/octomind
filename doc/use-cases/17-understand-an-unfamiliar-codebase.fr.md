# Construire une carte sourcée d’une base de code inconnue

Construisez une carte sourcée d’une base de code inconnue, des points d’entrée et de la propriété de l’état jusqu’aux tests et à un chemin d’exécution.

## Le problème

Vous rejoignez une équipe avec un dépôt hérité et devez faire un changement avant de comprendre comment tout s’assemble. Le
README décrit le produit, mais il ne dit pas où les requêtes entrent, quel code possède l’état ni quels tests
comptent. Utilisez une conversation persistante pour aller de l’arborescence à un chemin d’exécution concret, en gardant les preuves tirées du code
séparées des suppositions.

## Ce que vous allez mettre en place

- [Les instructions de projet et variables de gabarit](../usage/03-configuration.fr.md) dans `AGENTS.md`.
- [L’inspection des variables](../reference/01-cli-reference.fr.md) avec `octomind vars`.
- [Un rôle personnalisé](../usage/06-roles.fr.md) avec un [outil local de lecture de fichiers](../usage/17-local-tools.fr.md).
- [L’inspection du contexte et du modèle](../reference/02-session-commands.fr.md) avec `/context` et `/info`.
- [Une session nommée](../usage/05-sessions.fr.md) que vous pouvez reprendre pendant la prise en main.

## Prérequis

Utilisez Bash sous macOS ou Linux, à la racine du dépôt que vous voulez comprendre. Le dépôt doit déjà avoir des
fichiers sources suivis et un `README.md`. Vérifiez vos outils et votre connexion :

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

Confirmez le checkout et le README avant de commencer. `git ls-files` doit afficher des chemins sources :

```bash
git status --short
git ls-files
test -s README.md
```

Il vous faut l’autorisation d’envoyer le contenu de ce dépôt au fournisseur configuré. Pour une mise en place avec un fournisseur local, utilisez d’abord
[Garder le code privé dans des sessions à modèles locaux](18-private-code-with-local-models.fr.md). Le parcours suivant utilise
votre configuration et vos identifiants Octomind existants.

## Étapes

### 1. Examiner le contexte qu’Octomind peut collecter

Lancez les commandes de variables à la racine du dépôt. `{{README}}` vient du `README.md` du répertoire de travail.
`{{GIT_TREE}}` est construit à partir de la liste des fichiers suivis par Git ; il n’inclut ni les fichiers sources non suivis ni leur contenu.

La vue développée doit contenir le texte de votre README et des chemins suivis reconnaissables. Résolvez un mauvais répertoire ou un README
vide avant de continuer.

```bash
octomind vars
octomind vars --expand
```

### 2. Enregistrer les instructions de prise en main

Enregistrez ce bloc dans `<repository-root>/AGENTS.md`. Si le fichier existe déjà, ajoutez le bloc dans votre éditeur en
préservant les instructions existantes de l’équipe. Enregistrez-le avant d’ouvrir la nouvelle session.

Octomind charge `AGENTS.md` comme message d’instructions au démarrage de la session et développe ses variables. Garder ici l’objectif et les règles
de preuve évite de les répéter à chaque question. Ces instructions guident le modèle ; elles n’imposent pas une
limite de permission sur le système de fichiers.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. Donner au rôle un moyen de lire les sources

Créez `<repository-root>/.agents/tools/read_project_file`. Cette enveloppe vérifie qu’un chemin est suivi avant de le
lire et ajoute des numéros de ligne pour les citations. Son seul argument est un chemin relatif à la racine du projet.

Gardez cet outil pour du texte source. Un énorme fichier généré ou un binaire n’est pas un contexte de prise en main utile. L’enveloppe est un
lecteur pratique, pas un bac à sable de sécurité ; des liens symboliques suivis peuvent pointer ailleurs.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. Enregistrer un rôle pour des explications fondées sur les preuves

Repérez le répertoire de configuration actif. Cette commande gère à la fois le répertoire de données par défaut et un
`OCTOMIND_CONFIG_PATH` explicite. Lancez-la dans le shell que vous utiliserez pour les commandes suivantes :

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

Enregistrez la déclaration de rôle complète suivante au chemin `onboarding.toml` affiché. Utilisez un nouveau fichier ; si vous en avez déjà
un de ce nom, choisissez un autre nom `.toml` libre dans le même répertoire. Octomind fusionne ces fichiers avec la
configuration principale. La référence `core` utilise un serveur intégré livré et garde actif le chemin de liste d’outils MCP pour la découverte.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. Ouvrir une session nommée et examiner son contexte initial

Validez la configuration fusionnée, puis démarrez la session. Utilisez un nouveau nom pour votre premier parcours :

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. Vérifier ce que l’agent a réellement reçu

Tapez chaque commande séparément. `/info` identifie le rôle `onboarding`, le modèle et le nom de session. `/context user` doit
contenir les instructions développées, avec le contenu du README et l’arbre des fichiers suivis. `/mcp full` doit contenir
`read_project_file` avec un argument chaîne `path` obligatoire.

L’affichage du contexte examine les messages stockés. Il ne lit pas de nouveaux fichiers simplement parce que vous demandez à voir le contexte.

```text
/info
/context user
/mcp full
```

### 7. Demander la plus petite carte utile du dépôt

Commencez par l’orientation au lieu de demander à l’agent d’expliquer chaque fichier. Envoyez ce message et attendez la réponse.
Vous voulez trois chemins à examiner ensuite, avec une distinction nette entre ce que dit le README et ce que prouve le code.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. Suivre un chemin d’exécution et mettre l’explication à l’épreuve

Envoyez ces questions une à une, en attendant chaque réponse. La première resserre le périmètre ; la deuxième vérifie une branche
qu’un survol manque souvent ; la troisième relie l’explication aux tests.

Le dépôt détermine les réponses. N’acceptez ni noms de fichiers inventés ni l’affirmation que des tests ont réussi alors que cette session
n’a fait que lire leur code.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. Enregistrer le point d’arrêt et reprendre

Demandez dans la conversation un passage de relais compact, puis quittez. Attendez-le avant de taper `/exit` :

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

Reprenez depuis la même racine du dépôt. Omettre le rôle à la reprise préserve le rôle enregistré de la session :

```bash
octomind run --resume legacy-map
```

## Vérifier que ça marche

Dans la session reprise, examinez son identité et les résultats d’outils enregistrés :

```text
/info
/context tool
```

Cherchez la session `legacy-map`, le rôle `onboarding` et les résultats de lecture de fichiers de la discussion précédente. Posez une question de suivi
sur le chemin choisi ; le passage de relais existant doit encore être disponible dans la conversation. Vérifiez une ligne citée
contre le vrai fichier dans votre éditeur avant de vous servir de l’explication pour faire un changement.

## Variantes

- **Un autre sous-système.** Lancez `octomind run onboarding --name billing-map` et concentrez-vous sur une autre opération. Un nom
  déjà utilisé reprend cette conversation au lieu d’en démarrer une vierge.
- **Contexte de démarrage plus court.** Gardez le README dans `AGENTS.md` et retirez `{{GIT_TREE}}` quand l’arbre suivi est trop
  grand. Fournissez un petit ensemble de chemins pertinents dans votre première question.
- **Revenir à un travail récent.** Utilisez `octomind run --resume-recent` depuis le même répertoire de travail, ou un simple
  `octomind run --resume` pour le sélecteur interactif.

## Dépannage

**L’arbre est vide ou il manque un fichier.** `{{GIT_TREE}}` utilise `git ls-files`. Vérifiez que vous êtes dans le bon checkout
et que le fichier est suivi. Un fichier non suivi doit être fourni séparément ; le lecteur exige aussi des chemins suivis.

**Les nouvelles instructions n’apparaissent pas.** Enregistrez `AGENTS.md` à la racine du répertoire de travail de la session et démarrez une nouvelle
session nommée. Ne supposez pas que modifier le fichier réécrit une conversation existante. Utilisez `/context user` pour vérifier le texte chargé.

**L’agent ne peut pas lire les sources.** Examinez `/mcp full`, vérifiez le bit exécutable de l’enveloppe et confirmez que le rôle `onboarding`
référence toujours le serveur `core` livré. Un appel d’outil absent diffère d’un appel qui a échoué parce que
le chemin demandé n’est pas suivi.

**L’explication paraît sûre mais manque de preuves.** Demandez à l’agent de lire le fichier cité et de citer les lignes
pertinentes. Un README décrit un comportement voulu et le corps d’un test décrit une assertion ; ni l’un ni l’autre ne prouve un résultat
d’exécution actuel. Gardez les conclusions non étayées parmi les questions ouvertes du passage de relais.

## Voir aussi

- [Configuration](../usage/03-configuration.fr.md)
- [Référence de la CLI](../reference/01-cli-reference.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Outils locaux](../usage/17-local-tools.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Sessions](../usage/05-sessions.fr.md)
