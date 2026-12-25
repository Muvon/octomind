# Donner à votre équipe un agent de revue de version réutilisable

Empaquetez un agent de revue de version dans un tap (dossier ou dépôt Git d’agents) pour que chaque revue de l’équipe suive la même liste. Toute l’équipe l’installe, et la liste couvre le déploiement et le retour arrière.

## Le problème

Un membre de l’équipe sait quels détails de version comptent, mais ce savoir vit dans ses prompts et ses commentaires de revue. Les
autres demandent une revue de version et obtiennent des listes différentes, sans les détails de déploiement ou de retour arrière. Placez la méthode de revue
dans un agent nommé que tout le monde peut installer, en gardant le nom de produit de chaque équipe hors du manifeste partagé.

## Ce que vous allez mettre en place

- [La création et l’enregistrement d’un tap](../integration/04-tap-system.fr.md) avec `octomind tap init`.
- [Un manifeste d’agent](../integration/04-tap-system.fr.md) adressé par son nom.
- [Les entrées d’environnement du manifeste](../integration/04-tap-system.fr.md) avec `{{ENV:TEAM_PRODUCT}}`.
- [Des sessions interactives et en pipe](../usage/05-sessions.fr.md) utilisant le même agent.
- [La distribution et le retrait d’un tap](../integration/04-tap-system.fr.md) par GitHub ou un répertoire local.

## Prérequis

Utilisez Bash sous macOS ou Linux. Vérifiez Octomind et votre connexion existante :

```bash
octomind --version
octomind login
octomind config --validate
```

L’initialisation d’un tap utilise Git et un squelette téléchargé depuis le `muvon/tap` intégré. Le validateur du squelette peut
exiger Bash et Python avec la prise en charge de TOML. Vérifiez-les avant de commencer :

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

Utilisez Python 3.11 ou plus récent pour cette vérification. Il faut un accès réseau pour le premier téléchargement du squelette. Pour partager par
GitHub, connectez-vous à votre compte GitHub dans un navigateur et suivez ses
[instructions de création de dépôt](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository).
Les étapes de rédaction locale n’exigent pas de token GitHub.

## Étapes

### 1. Créer le tap sous votre nom de compte

Lancez ceci depuis un répertoire parent où vous gardez vos projets. Saisissez votre nom d’utilisateur GitHub à l’invite. `release-kit` est le
nom court du dépôt du tap ; `release-reviewer` est l’agent que vous créez aux étapes 2 et 3. Ce sont des
ressources que vous créez, pas un tap public préexistant.

La commande crée `./octomind-release-kit`, valide le squelette généré, initialise son dépôt Git et l’enregistre
localement. Elle génère un agent de départ à `agents/release-reviewer/default.toml`. Cherchez ce
répertoire et ce nom d’agent dans sa sortie.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. Repérer où va l’agent

L’agent de départ est `agents/release-reviewer/default.toml` dans le tap. Le répertoire `release-reviewer` est l’espace de noms de
l’agent (le nom que partagent ses compétences et ses variantes). Le fichier `default.toml` est son agent de base, le tag que vous
lancez est donc `release-reviewer`. Ajoutez les éventuelles compétences de revue de version sous `agents/release-reviewer/skills/`. Les capacités,
installateurs de dépendances, workflows et Agent Plugins ont leurs propres répertoires de premier niveau. Cet agent n’a besoin que de son
manifeste, car vous fournirez la note de version dans la conversation.

Examinez le modèle généré avant de le remplacer :

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. Enregistrer la méthode de revue de version

Remplacez `octomind-release-kit/agents/release-reviewer/default.toml` par ce manifeste complet. Enregistrez-le avant de lancer
l’agent pour la première fois, afin que la copie initiale en cache contienne vos instructions.

Les lignes de commentaire `Title` et `Description` décrivent l’agent quand on en cherche un. Octomind définit le `name` du premier
rôle avec le tag tiré du répertoire, gardez donc le nom que vous écrivez cohérent avec le chemin.

`TEAM_PRODUCT` est une entrée non secrète. La substitution met sa valeur directement dans le prompt ; n’utilisez pas ce champ pour des
identifiants. Omettez le profil de modèle pour que chaque installateur choisisse son propre modèle.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. Fournir l’entrée produit et démarrer l’agent

Utilisez la valeur de produit d’exemple pour la première exécution. Chaque membre de l’équipe peut exporter une autre valeur sans modifier le tap.
La même entrée apparaît dans le message de bienvenue, ce qui permet de vérifier la substitution avant d’envoyer une demande.

Si la variable n’est pas définie, Octomind peut vous demander une valeur et l’enregistrer dans le `.env` du répertoire courant.
L’exporter d’abord évite aussi les invites de saisie pendant les exécutions en pipe. Utilisez un texte simple sans caractères délimiteurs TOML.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. Éprouver la méthode de revue

Tapez cette note de version volontairement incomplète. Attendez la revue avant de saisir `/info` et `/exit`.

Attendez les quatre titres demandés et des questions sur les preuves manquantes de déploiement, de vérification et de retour arrière.
`Needs details` est le verdict demandé. Ce sont des critères d’acceptation du prompt, pas une sortie garantie du modèle.
`/info` permet de confirmer que le rôle actif est `release-reviewer`.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. Vérifier que l’entrée peut changer indépendamment du manifeste

Lancez une seconde revue avec un autre nom de produit et une note complète. Le modèle doit évaluer les preuves fournies
sous les mêmes titres. Il ne doit pas prétendre avoir effectué lui-même le déploiement par étapes ou l’exercice de retour arrière.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. Publier le manifeste et l’installer sur une autre machine

Sur GitHub, créez un dépôt nommé exactement `octomind-release-kit` sous le compte saisi à l’étape 1. Ajoutez-y votre
`agents/release-reviewer/default.toml` au même chemin relatif avec les
[instructions d’envoi de fichiers](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository) de GitHub.
Enregistrez la modification du dépôt. Ce seul manifeste suffit à cet agent ; il ne référence pas les fichiers du squelette.

Utilisez un dépôt public pour cet exemple. Sur une seconde machine avec Octomind installé et connecté, saisissez le nom
d’utilisateur de l’éditeur et installez-le. L’installateur fait correspondre `user/release-kit` à `user/octomind-release-kit` sur GitHub.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. Retirer l’installation quand vous avez fini de l’essayer

Quittez d’abord la session. Dans le même shell, où `TAP_OWNER` est défini, retirez le tap et examinez la liste des enregistrements.
Retirer un tap local préserve son répertoire source. Retirer un tap GitHub laisse son clone sur le disque. Aucune des deux opérations
ne vide les manifestes d’agents en cache, le seul retrait de l’enregistrement ne prouve donc pas que le tag ne peut plus tourner.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## Vérifier que ça marche

Sur votre machine de rédaction, gardez le tap local enregistré. Si vous l’avez retiré à l’étape 8, restaurez-le d’abord avec
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`. Envoyez ensuite une petite revue :

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

Cherchez les quatre titres de revue, les détails manquants et `Needs details`. Confirmez séparément la substitution du produit
par le message de bienvenue interactif. Comparez la même entrée sur la seconde machine pour vérifier le comportement partagé.

## Compétence ou variante

Un agent couvre tout un domaine de travail et fait le travail lui-même. Une spécialité à l’intérieur du domaine (une procédure, un format, une
juridiction, une plateforme) est une compétence de l’espace de noms de l’agent. C’est le cas par défaut, et c’est ainsi qu’est construit le tap
communautaire : 36 agents de base, des centaines de compétences rattachées à un espace de noms, aucune variante.

Une variante (`<namespace>:<variant>`) est l’exception. Elle est réservée à un tap privé, et seulement quand une compétence ne peut pas faire le travail.
Choisissez en posant ces questions, dans l’ordre :

1. L’agent a-t-il besoin d’instructions en plus pour une procédure, un format, une juridiction ou une plateforme ? Écrivez une compétence.
2. A-t-il besoin d’outils en plus de ceux de l’agent de base ? Écrivez une compétence qui les apporte avec `capabilities:` dans son
   frontmatter.
3. A-t-il besoin de son propre prompt système et de sa propre identité, de son propre ensemble de capacités (moins d’outils ou d’autres), de son propre
   modèle ou de ses propres règles de sécurité ? Écrivez une variante.

Voir [Système de taps](../integration/04-tap-system.fr.md#compétence-ou-variante) pour la disposition des deux.

## Variantes

- **Partager en local.** Donnez le répertoire du tap à un membre de l’équipe. Il peut l’enregistrer avec
  `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` sans le publier.
- **Utiliser un autre modèle.** Ajoutez `-m octohub:auto` à la commande d’exécution, ou configurez une correspondance `[taps]` de modèle par nom seul comme
  décrit dans le guide des taps. Un manifeste avec un modèle de rôle explicite l’emporte sur cette correspondance.
- **Un autre domaine de travail.** Copiez la méthode dans un nouveau `agents/<name>/default.toml`, changez le nom de rôle explicite
  pour qu’il corresponde, et fournissez une liste de contrôle adaptée au domaine de votre équipe.
- **Une spécialité.** Ajoutez une compétence rattachée à `agents/release-reviewer/skills/<skill>/SKILL.md` ; elle s’applique à l’agent
  de base et à toutes les variantes de l’espace de noms.
- **Une variante.** Seulement quand une compétence ne suffit pas (voir ci-dessus) : ajoutez `agents/release-reviewer/strict.toml`, un
  manifeste complet à lui. Démarrez-le avec `octomind run release-reviewer:strict` ; `octomind run release-reviewer`
  démarre toujours l’agent de base.

## Dépannage

**L’initialisation refuse la destination.** Choisissez une destination vide avec `--dir ./release-kit-draft`, ou utilisez votre
répertoire de tap existant. L’initialisation refuse les répertoires non vides et les ID de taps déjà enregistrés.

**L’ancien prompt tourne encore après une modification.** Le tag a son propre cache de manifeste, même pour les liens symboliques locaux. Supprimez seulement
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml`, puis démarrez une nouvelle session. Mettre seulement
`cache_ttl_hours = 0` permet encore une réponse en cache périmée pendant que le rafraîchissement a lieu en arrière-plan.

**L’entrée produit est fausse ou l’exécution la demande.** Exportez `TEAM_PRODUCT` dans le shell de lancement. Cherchez une
affectation ultérieure dans le `.env` de portée utilisateur ou de projet, qui peut remplacer les valeurs exportées. Une variable
d’environnement explicitement vide est acceptée comme entrée vide ; elle ne déclenche pas d’invite.

**L’installation depuis GitHub ne trouve pas l’agent.** Vérifiez le préfixe de dépôt `octomind-` et le chemin exact
`agents/release-reviewer/default.toml`. D’autres taps peuvent masquer le même nom d’agent, et le cache de manifestes peut préserver une
résolution antérieure. Examinez `octomind tap` et le manifeste en cache du tag avant de modifier encore le prompt.

## Voir aussi

- [Système de taps](../integration/04-tap-system.fr.md)
- [Rôles](../usage/06-roles.fr.md)
- [Sessions](../usage/05-sessions.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Variables d’environnement](../reference/04-environment-variables.fr.md)
