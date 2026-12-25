# Reporter les corrections d’un projet dans la session suivante

Gardez les corrections d’un projet comme leçons durables que le plugin Besydr ajoute seul au travail connexe des futures sessions de code Octomind. Une nouvelle configuration liste Besydr par
défaut.

## Le problème

Vous corrigez l’approche d’un agent le lundi, démarrez une nouvelle session le vendredi et retrouvez la même erreur.
L’ancienne conversation contient la correction, pas la nouvelle demande. Il vous faut une trace durable de la règle et un
moyen de voir si cette trace parvient réellement au modèle quand un travail connexe commence.

## Ce que vous allez mettre en place

- [L’apprentissage entre sessions](../usage/13-learning.fr.md), fourni par le plugin Besydr : extraction des leçons, stockage
  et rappel. Voir la [page de Besydr sur l’apprentissage](https://besydr.com/docs/learning).
- [`/done` et `/learning`](../reference/02-session-commands.fr.md) pour l’extraction et l’inspection des enregistrements.
  `/learning` existe tant que le plugin est connecté.
- Un [dossier de configuration et un rôle local](../usage/03-configuration.fr.md) distincts pour un exercice reproductible.

## Prérequis

Utilisez un shell Unix sur macOS ou Linux et Python 3.11 ou plus récent. Il vous faut le binaire Octomind installé et votre
connexion existante. Cet exercice utilise `octohub:auto` et ne nécessite aucun serveur MCP de mémoire externe.

```bash
octomind --version
octomind login
python3 --version
```

Si une connexion existe déjà, la commande indique que vous êtes déjà connecté. Gardez le terminal et la session ouverts
pendant l’extraction ; `/done` planifie un travail en arrière-plan sans attendre la fin de chaque opération de mémoire.

## Étapes

### 1. Créer un projet à l’identité stable

Les leçons à portée limitée utilisent le nom du dossier racine du dépôt (le nom du dossier de travail lui-même hors d’un
dépôt) et le nom du rôle. Utilisez le même dossier et le même rôle pour les deux sessions. Ne mettez pas la règle dans
`AGENTS.md` pendant cet exercice : elle serait alors aussi fournie au démarrage et rendrait l’expérience de rappel ambiguë.

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Vérifier que Besydr est connecté et que l’apprentissage est activé

Octomind n’apprend plus de lui-même ; c’est le plugin Besydr qui le fait. Une nouvelle configuration le liste, il n’y a donc
rien à activer ici. Vérifiez que la configuration générée liste le plugin et que son entrée ne contient pas
`enabled = false` :

```bash
grep besydr .octomind-config/config.toml
```

Quand le programme `besydr` n’est pas installé, Octomind le télécharge à la première utilisation. Besydr lit la clé du hub Octomind
enregistrée par `octomind login`. L’apprentissage est activé par défaut dans la configuration propre à Besydr
(`[learning] enabled = true`), tout comme ses règles générées (`[learning.evolution]`), qui transforment les leçons en compétences
et en garde-fous ; voir [la configuration de Besydr](https://besydr.com/docs/configuration). Définissez-y
`[learning.evolution] enabled = false` pour limiter cet exercice aux leçons.

Enregistrez `.octomind-config/90-learning.toml`. Ces tables de surcharge complètes fusionnent avec la configuration générée.

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Validez et démarrez la première session. Le rôle est local et défini explicitement ci-dessus ; aucun tap de développement
n’est nécessaire.

```bash
octomind config --validate
octomind run memory_demo
```

### 3. Énoncer la correction comme une règle durable de l’utilisateur

Envoyez la première ligne en un seul message et attendez la réponse. Envoyez ensuite la deuxième ligne.
La règle nomme ce dépôt afin que l’extracteur dispose d’une preuve de la portée projet. Les leçons courtes exigent une
citation mot pour mot d’un utilisateur réel et une vérification distincte à l’appui ; le conseil d’un agent ne devient pas
une règle de l’utilisateur.

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. Terminer la tâche et inspecter l’extraction

Tapez `/done` après la réponse. Octomind compresse la conversation et prévient le plugin Besydr avant de retirer quoi que ce
soit ; Besydr commence alors à extraire les leçons en arrière-plan.

Relancez `/learning list` une fois le travail en arrière-plan terminé. Il se peut qu’il n’y ait aucun nouvel
enregistrement : l’extraction rejette les éléments non étayés ou non réutilisables. Le fait que la commande rende la main ne
prouve pas qu’une leçon a été enregistrée.

```text
/done
/learning list
```

Trouvez la nouvelle règle dans la liste non filtrée. L’exemple ci-dessous inspecte la ligne 1 ; remplacez-la par le numéro de
ligne actuel dans la liste non filtrée si votre règle apparaît ailleurs. `show` recharge la liste non filtrée, les numéros
de ligne filtrés ne sont donc pas sûrs.
Cherchez le texte de la règle, le chemin du fichier, la portée, la session source et les références de preuve.

```text
/learning list
/learning show 1
```

### 5. Localiser les enregistrements sur le disque

Après avoir inspecté la règle enregistrée, quittez la session. Attendez d’abord la fin de l’extraction : Besydr extrait aussi
quand une session se termine normalement, mais fermer brutalement le terminal peut arrêter le client avant qu’il ne signale
la fin.

```text
/exit
```

Sur macOS et Linux, le dossier de données par défaut de Besydr est `~/.local/share/besydr`. Pour cet exercice, les leçons à portée
limitée se trouvent sous `learning/octomind-learning-demo/memory_demo/` ; les leçons globales sous `learning/_/`.
`BESYDR_DATA_DIR` déplace le dossier de données de Besydr. `OCTOMIND_DATA_DIR` et le remplacement du chemin de
configuration utilisé ici ne le déplacent pas.

Lancez cette commande pour afficher les dossiers réels et les chemins des enregistrements Markdown actifs sans supposer les
noms de fichiers générés :

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. Démarrer une nouvelle session et observer le rappel

Démarrez depuis le même dossier avec le même chemin de configuration exporté. N’utilisez pas d’option de reprise :
l’expérience exige une nouvelle conversation. Les enregistrements à portée limitée déjà stockés peuvent maintenant être
récupérés pour le même projet et le même rôle.

```bash
octomind run memory_demo
```

Posez une question sur le même travail sans répéter la règle elle-même. La réponse doit conserver `customer_label` sauf si un
renommage est explicitement demandé. Vérifiez ensuite `/info` : avec Besydr connecté, des lignes supplémentaires indiquent
ce que Besydr a fait dans cette session.

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. Distinguer un enregistrement stocké d’un enregistrement rappelé

`/learning list` montre le stockage. Le rappel est distinct : avant chacune de vos demandes, Besydr choisit des leçons et les
ajoute au contexte de l’agent. Les leçons sont classées selon la proximité de sens avec votre demande. La première demande d’une session peut
aussi utiliser des mots-clés de recherche, quand le modèle d’embedding n’est pas encore chargé ou que le contrôle de pertinence est désactivé.
Chaque nouvel ensemble remplace le précédent.

L’ensemble compte au maximum 2 000 tokens estimés, dont les leçons globales peuvent en utiliser au plus 512. Les leçons sont
admises entières, jamais coupées : une leçon enregistrée pertinente peut donc être écartée à cause du classement ou de la
place.

Utilisez une nouvelle demande connexe pour observer à nouveau la sélection :

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## Vérifier que ça marche

Dans la seconde session, inspectez l’enregistrement non filtré et déclenchez une demande connexe de plus :

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

Utilisez l’index réel de la liste non filtrée s’il n’est pas 1. Une règle stockée avec sa provenance montre que le stockage a
fonctionné. Une réponse qui conserve `customer_label` est compatible avec un rappel, sans le prouver : le modèle peut arriver
à la même réponse sans aide. Une leçon que Besydr écarte faute de place ou de pertinence compte comme un échec du test de
rappel, même si le stockage a réussi.

## Variantes

- Pour une préférence valable partout, indiquez explicitement qu’elle s’applique à tous les projets. L’extracteur décide de
  la portée avec prudence ; inspectez `scope` au lieu de supposer que la règle est devenue globale.
- Utilisez un rôle de développement existant pour un travail réel. L’agent `developer` utilise `developer` comme dossier de
  leçons ; passer de `memory_demo` à ce rôle n’y transporte pas les leçons de cet exercice.
- Dans les sessions longues, l’extraction peut aussi démarrer quand Octomind compresse de lui-même. Besydr extrait après la
  réussite de la compression ; aucun réglage ne force chaque conversation à produire une leçon.

## Dépannage

**Aucune leçon n’apparaît après /done.** Gardez le processus ouvert, attendez l’extraction et relancez la liste. Vérifiez que
l’entrée du plugin `besydr` n’est pas désactivée, que `[learning] enabled` vaut true dans la configuration de Besydr et que
la conversation contient une règle utilisateur explicite et réutilisable.
L’extracteur et le vérificateur peuvent rejeter un candidat à juste titre ; il n’existe aucune opération « enregistre cette
phrase » garantie.

**La leçon existe mais la session suivante l’ignore.** Vérifiez la clé de projet (le dossier qui contient `.git`) et la base
du rôle. Le rappel est limité par la pertinence et la place ; les faits du projet sont rappelés comme des hypothèses à
vérifier, pas comme des faits établis.

**La ligne affichée n’est pas celle de la liste filtrée.** Lancez `/learning list` sans motif et relevez l’index actuel de la
ligne voulue. Les mises à jour en arrière-plan peuvent changer l’ordre. `show` et `delete` utilisent la liste active non
filtrée actuelle.

**Des enregistrements anciens manquent dans la liste active.** La rétention peut les déplacer sous le dossier `.archive/` de
leur portée. Les enregistrements froids restent sur le disque et sont pris en compte par une récupération lexicale bornée. La
commande explicite `/learning clear` supprime les enregistrements actifs et froids du rôle et du projet courants ; elle
laisse les enregistrements globaux.

## Voir aussi

- [Apprentissage entre sessions](../usage/13-learning.fr.md)
- [Plugin Besydr](../usage/14-supervisor.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Configuration](../usage/03-configuration.fr.md)
