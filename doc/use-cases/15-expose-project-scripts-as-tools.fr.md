# Laisser l’agent lancer correctement les vérifications de votre projet

Exposez les scripts du projet comme outils locaux typés pour que les agents de code IA lancent les bons builds, tests et publications de votre dépôt.

## Le problème

Votre équipe a déjà des scripts de build, de test et de publication, mais une nouvelle session d’agent ne connaît ni leurs noms ni leurs
arguments. Vous réexpliquez sans cesse les mêmes commandes, et l’agent y substitue parfois une commande de test générique qui
manque les vérifications de votre projet. Donnez à votre script une description découvrable et des arguments typés pour que l’agent puisse l’appeler
directement.

## Ce que vous allez mettre en place

- [Des outils locaux](../usage/17-local-tools.fr.md) découverts dans `.agents/tools/` de votre répertoire de travail.
- [Des descriptions d’outils et des schémas d’arguments](../usage/17-local-tools.fr.md) générés à partir des en-têtes de scripts.
- [L’inspection MCP](../reference/02-session-commands.fr.md) avec `/mcp list` et `/mcp full`.
- [Des sessions en pipe](../usage/05-sessions.fr.md) pour répéter la même vérification depuis votre terminal.

## Prérequis

Utilisez macOS ou Linux avec Bash et les utilitaires habituels en ligne de commande. Vérifiez le binaire et le shell :

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

Connectez-vous au hub Octomind, le service de modèles qu’utilise la configuration par défaut. Si vous n’êtes pas connecté, cette commande
lance une connexion par navigateur ; sinon elle signale que vous êtes déjà connecté :

```bash
octomind login
```

Vous utiliserez l’agent `assistant` par défaut du tap intégré et votre modèle configuré. Vérifiez la configuration avant de créer
des fichiers :

```bash
octomind config --validate
```

Cherchez `Configuration is valid.` Aucun serveur MCP externe ni gestionnaire de paquets n’est nécessaire pour le script d’exemple.

## Étapes

### 1. Créer un petit projet avec un vrai script de vérification

Lancez ces commandes dans Bash depuis un répertoire où vous faites des essais. Utilisez un nouveau répertoire pour que l’exemple ne puisse pas
écraser les scripts d’un projet existant. La vérification contrôlera que le README du projet existe et a du contenu.

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. Envelopper le script en outil local

Enregistrez l’enveloppe suivante dans `octomind-tools-lab/.agents/tools/project_check`. Son nom de fichier devient le nom de l’outil.
Utilisez des lettres, chiffres, tirets bas ou traits d’union ; n’ajoutez pas d’extension `.sh` au fichier de l’outil.

Le bloc de commentaires contigu fournit le schéma. `*suite` rend l’argument chaîne obligatoire. `verbose` est un booléen
optionnel. Le script vérifie tout de même ses entrées ; un schéma ne remplace pas la validation du script.

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. Vérifier l’enveloppe avant de demander à un modèle de l’utiliser

Octomind lance l’enveloppe avec le répertoire de travail de la session comme répertoire courant. Les arguments arrivent à la fois comme objet JSON
sur stdin et comme variables d’environnement `OCTOMIND_PARAM_<UPPERCASE_NAME>`. Cette enveloppe utilise la forme environnement.

Un stdout réussi devient le résultat de l’outil. Un code non nul produit un résultat d’erreur ; stderr y est inclus avec un marqueur
`[stderr]`. Pour cette vérification directe dans le shell, attendez deux lignes : `Checked README.md from the project root`, puis
`PASS: docs`.

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. Examiner l’outil découvert

Démarrez la session depuis `octomind-tools-lab`, où vit `.agents/tools/`. Un script d’un autre répertoire de travail
ne devient pas un outil de cette session.

```bash
octomind run assistant
```

### 5. Lire le schéma et appeler la vérification

Tapez les entrées suivantes séparément à l’invite d’Octomind. `/mcp list` doit inclure `project_check` sous `local`.
`/mcp full` doit montrer sa description, la chaîne obligatoire `suite` et le booléen optionnel `verbose`.

La dernière entrée est votre demande au modèle. Sa formulation peut varier ; la sortie du script réussi est `PASS: docs`.
Vérifiez l’activité réelle de l’outil avant d’accepter le résumé de l’agent.

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. Confirmer que les échecs du script atteignent l’agent

Demandez une suite non prise en charge. Votre enveloppe la transmet au script, qui écrit `Unsupported suite: missing; choose
docs` sur stderr et quitte avec le code 2. L’agent doit signaler une vérification échouée, pas affirmer que la doc a réussi.

Terminez par `/exit` pour revenir à votre shell après la réponse.

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. Répéter l’appel réussi sans session interactive

Passez le prompt par stdin. L’argument positionnel de `run` est le rôle, pas le message. Cette invocation utilise le
même répertoire de travail et découvre la même enveloppe.

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## Vérifier que ça marche

Démarrez une autre session dans `octomind-tools-lab` :

```bash
octomind run assistant
```

Examinez le schéma et demandez un appel :

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

Cherchez `project_check`, ses deux paramètres et un résultat d’outil réussi contenant `PASS: docs`. Une phrase annonçant
un succès sans appel d’outil ne vérifie ni la découverte ni l’exécution.

## Variantes

- **Script de test existant.** Remplacez l’invocation `exec bash scripts/check.sh` de l’enveloppe par le script documenté de votre équipe
  et les arguments pris en charge. Gardez les valeurs de paramètres entre guillemets et conservez le code de sortie du script.
- **Script de build ou de déploiement.** Créez une enveloppe exécutable distincte avec un nom et une description différents. Si votre
  script de déploiement a un mode d’essai à blanc documenté, exposez ce mode explicitement avant d’activer les vrais déploiements.
- **Arguments structurés.** Utilisez les types d’en-tête `array` ou `object` et analysez le JSON de stdin dans votre script. Les valeurs complexes
  sont aussi des chaînes JSON dans leurs variables d’environnement.
- **Automatisation.** Utilisez la commande en pipe de l’étape 7 dans un job qui a déjà les identifiants Octomind et le checkout du
  projet. Choisissez `--format jsonl` quand le consommateur a besoin d’événements de session structurés.

## Dépannage

**L’outil manque dans `/mcp list`.** Vérifiez le répertoire de travail de la session, le bit exécutable et le nom de fichier.
L’en-tête a besoin d’une `@description` non vide. Gardez tous les tags d’en-tête ensemble au-dessus de la première ligne vide qui suit le début de l’en-tête, ainsi que de la première instruction exécutable. Seules les 80 premières lignes sont analysées. L’agent `assistant` par défaut a des serveurs MCP ; un
rôle personnalisé sans serveur MCP ne reçoit aucun outil local.

**Le script voit un argument vide.** Utilisez `OCTOMIND_PARAM_SUITE`, pas `SUITE`. Les paramètres optionnels peuvent être absents,
donnez donc leurs valeurs par défaut dans l’enveloppe. Gardez la vérification de l’argument obligatoire même si l’en-tête marque `suite` comme obligatoire.

**L’enveloppe marche à la main mais ne trouve pas les fichiers du projet en session.** Les chemins relatifs se résolvent depuis le répertoire de travail
de la session, pas depuis `.agents/tools/`. Démarrez Octomind à la racine du projet ou utilisez la variable d’environnement
`OCTOMIND_WORKDIR` fournie dans votre enveloppe.

**Un long script dépasse le délai.** L’exécution d’un outil local a un délai de 300 secondes. Découpez l’opération en vérifications bornées ou
utilisez votre système de jobs existant pour les travaux plus longs. Un commentaire `timeout` dans l’en-tête du script ne configure pas cette limite.

## Voir aussi

- [Outils locaux](../usage/17-local-tools.fr.md)
- [Outils MCP](../usage/07-mcp-tools.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Sessions](../usage/05-sessions.fr.md)
