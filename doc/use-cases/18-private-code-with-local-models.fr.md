# Garder le code privé dans des sessions à modèles locaux avec Ollama

Configurez avec Ollama des sessions à modèle local qui gardent le code privé sur votre machine et rendent explicite tout passage à un modèle
dans le cloud.

## Le problème

Vous avez besoin d’aide pour comprendre du code privé, mais votre équipe ne peut pas l’envoyer à un modèle hébergé. Vous voulez peut-être aussi que les
explications courantes passent par votre propre machine plutôt que par une API payante. Choisir un nom de modèle à l’allure locale ne suffit pas : le
point de terminaison, les requêtes internes aux modèles et tout passage ultérieur à un rôle cloud comptent.

## Ce que vous allez mettre en place

- [Le routage vers le fournisseur Ollama](../usage/04-providers.fr.md) par un `OLLAMA_API_URL` local explicite.
- [Une configuration isolée](../usage/03-configuration.fr.md) avec un modèle principal local, un modèle local pour la compression
  (le raccourcissement d’une longue conversation) et le plugin Besydr désactivé.
- [Le choix du modèle par rôle](../usage/06-roles.fr.md) pour les conversations privées et publiques.
- [Une correspondance de modèle par tap](../integration/04-tap-system.fr.md) pour un agent rédigé en local.
- [Les surcharges à l’exécution et leur inspection](../reference/02-session-commands.fr.md) avec `-m` et `/info`.

## Prérequis

Utilisez Bash sous macOS ou Linux. Vérifiez Octomind, votre connexion existante pour l’exemple cloud plus loin et les utilitaires servant à
configurer le tutoriel :

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

Installez Ollama et téléchargez un modèle que votre machine peut faire tourner à l’aide de sa [documentation de la CLI](https://docs.ollama.com/cli).
Choisissez un modèle stocké en local, pas un modèle cloud. Vérifiez la commande installée et la liste des modèles du serveur :

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

La dernière commande doit renvoyer un tableau `models` contenant le modèle choisi, comme le documente l’API
[de liste des modèles](https://docs.ollama.com/api/tags) d’Ollama. La disponibilité des modèles, les besoins en mémoire et les fonctions gérées
dépendent de votre installation. Vous saisirez le nom réellement installé au lieu de télécharger ici un modèle codé en dur.
Le démarrage d’un tap a aussi besoin de Git et d’un accès réseau initial pour télécharger son tap de repli intégré.

## Étapes

### 1. Désactiver les fonctions cloud d’Ollama

Suivez les [instructions de désactivation du cloud](https://docs.ollama.com/faq) d’Ollama pour un service existant, puis redémarrez-le. Confirmez
que ses journaux contiennent `Ollama cloud disabled: true`. Le réglage doit atteindre le processus du serveur Ollama, pas seulement Octomind.

Si vous lancez le serveur à la main, arrêtez d’abord l’instance existante et lancez ceci dans un terminal séparé. Laissez-le
tourner pendant que vous continuez dans votre terminal d’origine :

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. Choisir le modèle installé et le point de terminaison local

Saisissez un nom de modèle exactement tel que le liste `ollama ls`, sans préfixe de fournisseur `ollama:`. Le shell ajoute le préfixe pour
Octomind. Par exemple, `ollama:glm-5.3` figure dans le guide des fournisseurs, mais il n’est utilisable que si votre serveur peut réellement
héberger ce modèle. Choisissez le modèle que vous avez déjà.

Par défaut, les modèles `ollama:` envoient leurs requêtes à `https://ollama.com/v1/chat/completions`, qui est le cloud d’Ollama. Définissez
vous-même l’URL locale complète de Chat Completions. Ollama documente cette API sous
[compatibilité OpenAI](https://docs.ollama.com/api/openai-compatibility).

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. Créer une configuration séparée pour ces sessions

Créez un nouveau répertoire d’expérience hors de votre dépôt privé. Octomind génère sa configuration par défaut complète
quand le répertoire de configuration indiqué n’a aucun fichier TOML. Votre connexion existante reste disponible, car seul l’emplacement de la
configuration change, pas le répertoire de données.

La validation initiale génère et vérifie les valeurs par défaut ; elle n’envoie aucun prompt de code. Gardez ce shell ouvert, car
les commandes suivantes utilisent ses variables d’environnement.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. Enregistrer la configuration de routage des modèles

Enregistrez cette surcouche complète sous `octomind-private-lab/settings/privacy.toml`. Elle fusionne avec le `config.toml` généré.
L’étape suivante remplace le nom local d’exemple par votre choix réel avant le début de toute conversation.

Le modèle principal et le modèle de compression restent locaux. Le plugin Besydr est désactivé : il fait ses propres appels aux
modèles, avec ses propres modèles (`octohub:auto`, le hub Octomind dans le cloud, par défaut), et leur envoie du texte de session. Le
rôle privé a sa propre table de modèle ; le rôle public utilise le hub Octomind. Les références de serveurs vides et l’activation
automatique coupée gardent cet exemple centré sur du texte collé. Démarrez dans ce nouveau répertoire, sans outils ni
instructions propres à un projet.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. Indiquer votre modèle local et confirmer le point de terminaison

Ce petit script remplace chaque modèle local d’exemple dans la surcouche. La mise entre guillemets JSON produit aussi une chaîne
TOML basique valide pour un identifiant de modèle ordinaire. Il n’écrit que `settings/privacy.toml`.

Enregistrez aussi un `.env` de projet avec le point de terminaison explicite. Octomind charge le `.env` de portée utilisateur après les valeurs exportées, puis
le `.env` du projet en dernier. L’affectation du projet empêche un ancien point de terminaison de portée utilisateur de rediriger cette session.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. Vérifier une réponse locale avant de coller du code privé

Utilisez une session neuve. `-m` choisit le modèle principal pour cette exécution. La compression utilise toujours le modèle de la
surcouche que vous venez d’enregistrer.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

Tapez chaque entrée séparément. `/info` doit montrer votre modèle `ollama:` et le rôle `private_review`. Utilisez d’abord cet exemple
inoffensif, puis examinez à nouveau après la réponse. L’explication correcte est que la tranche exclut le dernier élément.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. Appliquer une correspondance par nom à un agent de tap

Créez votre propre répertoire de tap local et enregistrez le manifeste ci-dessous sous
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`. Cet agent vient du fichier que vous
créez ; il n’est pas supposé exister dans le tap intégré.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

Le rôle n’a pas de `[roles.model]`, l’entrée `[taps]` de `privacy.toml` choisit donc son modèle principal. `PRIVATE_WORKSPACE` est une
étiquette non secrète qu’Octomind remplit quand il charge le manifeste.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. Lancer l’agent associé

Enregistrez le répertoire comme tap local. `tutorial/private-notes` n’est qu’un enregistrement local dans cet exemple ; aucun dépôt
distant n’est nécessaire. Vérifiez `/info` dans la session obtenue, puis `/exit` avant de continuer.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. Garder le travail cloud dans une conversation publique neuve

Lancez le rôle cloud depuis le répertoire `public` vide, avec un nouveau processus et une nouvelle session. Le chemin de configuration absolu pointe toujours
vers les réglages de votre labo. Ne reprenez pas une conversation privée avec une surcharge cloud : son historique peut être envoyé au
nouveau fournisseur.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## Vérifier que ça marche

Démarrez une nouvelle conversation locale et examinez-la avant et après une demande inoffensive :

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

Cherchez le modèle `ollama:` choisi. Dans un second terminal, `ollama ps` doit montrer le modèle chargé sur votre serveur.
Vérifiez que `settings/privacy.toml` attribue le même fournisseur local au principal et à la compression et désactive l’entrée du plugin
`besydr`. `/info` indique le modèle principal de la session ; ce n’est ni un audit de chaque requête interne ni la preuve d’un trafic
réseau nul. Cette mise en place contrôle le routage des modèles, pas les permissions réseau du système.

## Variantes

- **Un autre modèle installé.** Changez les noms de modèles locaux aux quatre emplacements de la surcouche. Un changement `-m` sur le seul principal
  ne met pas à jour la compression. Choisissez un modèle avec les fonctions et la taille de contexte que votre travail exige.
- **Besydr avec des modèles locaux.** Les modèles de Besydr se règlent dans son propre fichier de configuration, pas dans celui d’Octomind : `[model] name`
  et `[decision] model` (voir [la configuration de Besydr](https://besydr.com/docs/configuration)). Faites pointer les deux vers des modèles `ollama:`
  et lancez `besydr config`, qui affiche les modèles que Besydr utilisera, avant de retirer la surcharge `plugins`.
  Les réglages d’Octomind ne contrôlent pas où Besydr envoie du texte.
- **Configuration privée seule.** Retirez la déclaration du rôle `public_brief` et ses tables imbriquées pour omettre l’exemple
  cloud. Gardez le modèle de compression en local.
- **Revenir aux réglages normaux.** Dans un nouveau shell, votre chemin de configuration exporté est absent. Dans ce shell, utilisez
  `unset OCTOMIND_CONFIG_PATH` avant une nouvelle exécution pour retrouver l’emplacement de configuration par défaut.

## Dépannage

**La requête part vers un point de terminaison cloud.** Vérifiez les affectations dans le `.env` du projet et de portée utilisateur, l’`OLLAMA_API_URL` complète
et le message de cloud désactivé dans le journal du serveur Ollama. Redémarrez le serveur après avoir changé ses réglages.

**Le modèle est absent ou échoue pendant une requête.** Comparez son nom exact avec `ollama ls`. La validation de la configuration ne
charge pas les poids du modèle et ne prouve pas la compatibilité d’API. Consultez les journaux d’Ollama, la mémoire disponible et le contexte et
les sorties structurées que gère le modèle ; les requêtes de compression peuvent exiger plus qu’une simple complétion de texte.

**La correspondance de tap semble ignorée.** Un modèle de rôle explicite dans un manifeste l’emporte sur `[taps]` ; `-m` l’emporte
sur les deux. Le manifeste d’exemple omet volontairement un modèle de rôle. Vérifiez le manifeste en cache du tag si vous l’avez modifié après
sa première exécution, en suivant la procédure de cache du guide des taps.

**La première réponse locale fonctionne, mais les requêtes suivantes utilisent un autre modèle.** Examinez le nom du modèle de compression, les surcharges
de rôle, le répertoire de configuration choisi et le fait que l’entrée du plugin `besydr` est désactivée. N’utilisez jamais `/model` pour passer une
conversation privée à un fournisseur cloud. Commencez le travail public dans une conversation neuve sans instructions ni fichiers privés dans
son contexte.

## Voir aussi

- [Fournisseurs](../usage/04-providers.fr.md)
- [Configuration](../usage/03-configuration.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Compression](../usage/08-compression.fr.md)
- [Plugin Besydr](../usage/14-supervisor.fr.md)
