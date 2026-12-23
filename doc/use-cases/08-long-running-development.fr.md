# Développement de longue durée : reprendre des sessions d’agent IA nommées

Avec des sessions nommées et la reprise, poursuivez un développement sur plusieurs séances, avec un travail enregistré et un contexte maîtrisé. Ce guide
explique aussi la croissance du contexte et ce qu’une session reprise peut reconstruire.

## Démarrer et reprendre une tâche

Les sessions nommées persistent sur disque un état de conversation reconstructible. Reprenez la même session pour poursuivre sa tâche ; démarrez une
autre session quand il vous faut une conversation indépendante.

### Jour 1 : démarrer la tâche

```bash
octomind run --name auth-refactor
```

Dans votre projet, donnez explicitement la tâche et ses contraintes :

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

Terminez la séance avec la commande de session :

```text
/exit
```

Les messages et mises à jour d’état sont journalisés pendant le travail ; une sortie normale enregistre aussi les métadonnées de session. Ne comptez pas sur la fermeture
brutale du terminal pour terminer le travail en arrière-plan ou l’extraction de leçons.

### Jour 2 : reprendre le contexte enregistré

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

La conversation active est reconstruite à partir du journal, avec les points de compression et les connaissances conservées.
L’historique compressé revient sous forme de résumés, pas avec chacun des messages d’origine dans le contexte du modèle. Reprendre sans
tag explicite restaure le rôle enregistré ; fournir un tag sélectionne délibérément ce rôle à la place.

### Jour 3 : reprise rapide

Vous ne vous souvenez pas du nom exact de la session ? Utilisez `--resume-recent` :

```bash
octomind run --resume-recent
```

Cela sélectionne la session modifiée le plus récemment dont le nom contient le nom de base du répertoire courant en tant que
**segment délimité par des tirets**, comme `-myproject-`. Un nom personnalisé comme `auth-refactor` peut ne pas correspondre du tout ; utilisez
`--resume auth-refactor` pour lui. Des répertoires de même nom de base peuvent correspondre aux mêmes sessions enregistrées.

Pour un sélecteur interactif des sessions enregistrées, utilisez `--resume` seul (un terminal est requis) :

```bash
octomind run --resume
```

Ou listez toutes les sessions :

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## Configurer la gestion du contexte

La compression automatique est activée dans le gabarit de configuration par défaut. Voici les limites livrées, copiées de ce gabarit ; placez
les champs racine avant tout en-tête de table dans votre fichier de configuration :

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| Champ | Défaut | Signification |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | Plafond de contexte, en plus borné par la fenêtre du modèle moins la réserve de sortie ; `0` n’utilise que la borne du modèle |
| `compression.threshold` | `120000` | Déclencheur automatique de base en tokens absolus ; `0` désactive l’éligibilité automatique |
| `compression.knowledge_retention` | `25` | Entrées de connaissances critiques conservées ; `0` désactive l’élagage de ces entrées |
| `compression.analysis_findings_max_tokens` | `6000` | Budget de tokens des résultats d’analyse conservés ; `0` désactive leur conservation |

Le déclencheur de base croît géométriquement pendant un long tour autonome et se réinitialise à un vrai nouveau tour utilisateur. La profondeur et
le moment de la compression tiennent aussi compte de la croissance mesurée et de l’économie attendue. La compression ordinaire peut tourner en arrière-plan
pendant que l’agent travaille ; le résumé est appliqué à une limite de tour ultérieure. Près du plafond de contexte, la compression est forcée
et attendue. Si le contexte restant dépasse encore le plafond utilisable, la requête échoue au lieu d’envoyer un
prompt trop grand.

La compression automatique préserve l’échange en cours et les consignes des compétences actives. `/done` utilise le même mécanisme de compression
comme limite de tâche explicite : il peut replier toute la tâche et ne préserve pas les compétences injectées. Aucune des deux voies ne garantit
que chaque détail survivra au résumé. Le modèle de compression se configure séparément sous `[compression.model]` ; voir
[Compression du contexte](../usage/08-compression.fr.md) pour toute la mécanique.

## Conduire une longue session

Examinez l’usage et les messages actuellement dans le contexte :

```text
/info
/context
/context large
```

`/context large` filtre les messages dont le texte dépasse 1000 octets. Il examine le contexte actif, pas tout le
journal historique.

### Terminer une tâche ou démarrer la phase suivante

```text
/done
```

`/done` force la compression sans attendre les seuils automatiques ni les garde-fous de coût. Dans les sessions CLI, ajoutez la demande
suivante pour compresser d’abord puis traiter ce texte comme un nouveau message utilisateur :

```text
/done focus on the API layer and the migration plan
```

Le texte ajouté n’oriente pas le résumé de compression. Un `/done` seul rend la main après la compression ; il ne quitte pas la
session. Le chemin de prompt ACP accepte aussi des instructions à la suite ; les messages de commande WebSocket et les appels d’extension de commande
ACP utilisent le gestionnaire générique et doivent envoyer le prompt suivant séparément.

La commande `reduce` configurée est une transformation ACP distincte, indépendante de la compression automatique :

```text
/run reduce
```

Utilisez-la seulement si l’entrée `reduce` figure dans votre configuration `[[commands]]`, comme dans le gabarit par défaut.

### Garder les tâches liées dans des sessions séparées

Travaillez sur des tâches liées en parallèle avec des sessions séparées :

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` examine les sessions enregistrées ; elle ne change pas de conversation. Quittez la session courante et reprenez-en une autre :

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

Pour repartir de zéro dans une session interactive, `/new` accepte un **titre d’affichage** optionnel et génère un nouvel ID de
session. Le titre n’est pas un nom de session pouvant être repris :

```text
/new Investigate the CSRF bug
```

Chaque session a son propre état de conversation. Elle ne crée pas de branche Git et n’isole pas les fichiers de l’arbre de travail.

### Combiner avec des agents

Pour les grandes tâches, déléguez des recherches ciblées en gardant la session principale comme dossier de la tâche. Avec l’agent
`context_gatherer` du gabarit par défaut configuré, demandez :

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

Voir [Délégation multi-agents](05-multi-agent-delegation.fr.md) pour la mise en place des agents, les arguments d’outils et le comportement d’exécution.

### Conserver les connaissances d’une session à l’autre

La compression résume une seule session. Le plugin Besydr, qu’une nouvelle configuration liste par défaut, stocke des leçons choisies et
fondées pour les retrouver d’une session à l’autre, avec des enregistrements de projet et de rôle et des règles globales d’utilisateur.
Octomind ne le fait pas lui-même : sans le plugin, il n’y a pas d’apprentissage, et ses réglages sont dans la configuration de Besydr,
pas dans `config.toml`.

`/done` signale la conversation au plugin avant qu’elle soit repliée, l’extraction de leçons peut donc partir des messages d’origine.
Besydr extrait aussi quand une session se termine normalement ; fermer brutalement le terminal peut arrêter le client avant qu’il
signale la fin de sa session, et rien n’est alors extrait de cette session.

Le rappel ajoute au contexte de la requête courante un ensemble borné de leçons. Il ne copie pas l’historique complet d’une autre
session dans la nouvelle et ne garantit pas que chaque leçon sera rappelée. Avec le plugin connecté, examinez les leçons stockées
après l’extraction :

```text
/learning
/learning show 1
```

Utilisez un index renvoyé par `/learning`. Voir [Apprentissage entre sessions](../usage/13-learning.fr.md) et
[la page sur l’apprentissage de Besydr](https://besydr.com/docs/learning) pour la formation, le rappel et le retrait des leçons.

## Dépanner la reprise et la compression

**Pourquoi `/done` dit-il qu’il n’y a rien à compresser ?** Sa plage candidate exige au moins trois messages utilisateur ou assistant
(la compression ordinaire en exige cinq). Ce sont des tailles minimales de plage, pas des messages conservés à la fin. Une courte
conversation ou un second `/done` après le repli de la tâche peut n’avoir aucune plage éligible.

**Pourquoi ma session n’a-t-elle pas été trouvée ?** `--resume NAME` exige une session existante et lisible. Utilisez l’ID exact donné par `/list`
ou par le sélecteur, le même `OCTOMIND_DATA_DIR` et un `--resume` explicite pour les noms personnalisés. Pour des données isolées :

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**Pourquoi les outils ou jobs d’hier manquent-ils ?** La reprise reconstruit l’état de la conversation, pas les sous-processus vivants.
Rétablissez les connexions nécessaires et revérifiez tout travail qui tournait à l’arrêt. Persistez la configuration MCP
dynamique avant de quitter si vous voulez la retrouver ensuite ; voir [Serveurs MCP dynamiques](06-dynamic-mcp-servers.fr.md).

**Pourquoi l’IA doit-elle réexaminer un fichier ?** L’état de conversation enregistré et les résumés de compression peuvent décrire un
checkout plus ancien. Demandez-lui d’examiner les fichiers actuels avant de continuer, surtout après des changements hors de la session.

## Référence de la persistance

Les sessions sont des fichiers `.jsonl.zst` en ajout seul (lignes JSON compressées en zstd) sous le répertoire `sessions` d’Octomind :

| Plateforme ou surcharge | Répertoire |
|---|---|
| Défaut macOS/Linux | `~/.local/share/octomind/sessions/` |
| Défaut Windows | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR` défini | `$OCTOMIND_DATA_DIR/sessions/` |

La reprise rejoue les enregistrements de messages et des marqueurs comme `SUMMARY`, `COMPRESSION_POINT`, `RESTORATION_POINT`,
`KNOWLEDGE_ENTRY` et `COMMAND`. Les instantanés de plan et de planification restaurent leurs états respectifs.

| État enregistré | Comportement à la reprise |
|---|---|
| Messages, appels d’outils et résultats | Reconstruit la vue active après les marqueurs de compression et de restauration |
| Comptabilité des tokens et des coûts | Restaure les métadonnées cumulées enregistrées et les relevés d’utilisation plus récents |
| Connaissances de compression | Rejoue les entrées de connaissances conservées ; les résumés remplacent les plages compressées |
| Planifications | Restaure le dernier `SCHEDULE_SNAPSHOT` lisible |
| Modèle et rôle | Restaure l’état enregistré, sous réserve de surcharges explicites au démarrage |
| Pièces jointes image/vidéo | Sérialisées avec leurs enregistrements de messages ; leur présence dans le contexte actif suit la conservation des messages |

Les jobs en cours et les enregistrements de serveurs dynamiques relèvent de l’état d’exécution. Enregistrer une conversation ne redémarre pas un processus en
arrière-plan et ne reprend pas une exécution de workflow interrompue.

Implémentation : [rejeu de session](../../src/session/persistence.rs),
[compression](../../src/session/chat/conversation_compression/mod.rs), [plages
de compression](../../src/session/chat/conversation_compression/range.rs) et [configuration
par défaut](../../config-templates/default.toml).

## Voir aussi

- [Sessions](../usage/05-sessions.fr.md)
- [Compression du contexte](../usage/08-compression.fr.md)
- [Apprentissage adaptatif](../usage/13-learning.fr.md)
- [Serveurs MCP dynamiques](06-dynamic-mcp-servers.fr.md)
- [Délégation multi-agents](05-multi-agent-delegation.fr.md)
