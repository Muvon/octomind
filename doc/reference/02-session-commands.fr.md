# Référence des commandes de session : les commandes slash

Pilotez une session CLI ou construisez un client ACP ou WebSocket avec cette référence : chaque commande slash, ses arguments et sa
sortie, et les différences entre transports.

## Pour commencer

```bash
octomind run
```

Tapez une commande par saisie. La plupart des commandes découpent leurs arguments aux espaces ; `/schedule` gère en plus des arguments `key=value`
entre guillemets. Ne collez pas de commentaires shell après les commandes slash : ils deviendraient des arguments.

```text
/help
/model
/role
/info
```

Dans la CLI interactive, tapez `!` pour voir le libellé **Shell** et des suggestions. Continuez à taper puis appuyez sur Entrée pour lancer exactement votre commande, par exemple `!git status`.
Tab ouvre le sélecteur de complétion (Entrée choisit, Échap ferme). Les chemins se complètent en local ; les noms de commandes viennent du zsh local quand il est installé, sans les plugins utilisateur.
L’exécution utilise l’outil MCP `shell` activé pour le rôle, y compris accordé par une capacité. Aucun serveur n’est codé en dur et taper `!` n’accorde aucune permission de shell.
La commande et le résultat de l’outil restent dans le contexte de session pour la requête suivante au modèle ; Entrée ne demande pas de réponse au modèle.
Comme toute saisie non indentée, la commande est enregistrée dans l’historique de la CLI. Utilisez des commandes non interactives, pas des éditeurs en terminal.
Mettez une espace au début pour envoyer un `!` littéral en discussion. Un texte multiligne, des images Markdown et Ctrl+G n’exécutent jamais de commande.

## Résumé des commandes

| Commande | Rôle |
|---------|---------|
| `/?` | Alias de `/help` |
| `/help` | Afficher la liste d’aide du terminal plus les commandes `/run` personnalisées |
| `/exit` (`/quit`) | Quitter la session |
| `/clear` | Effacer l’écran du terminal |
| `/list [PAGE]` | Lister les sessions enregistrées |
| `/new [TITLE]` | Démarrer une session neuve au nommage unifié (titre optionnel) |
| `/rename [TITLE]` | Définir ou effacer le titre de la session courante |
| `/info` | Afficher les statistiques de session (tokens, coût, cache, compression) |
| `/status [agents [ID]\|monitors\|jobs]` | Afficher l’activité en cours du processus pour cette session |
| `/report` | Rapport d’utilisation détaillé par requête |
| `/usage` | Afficher l’usage, les quotas et le solde du compte Octomind |
| `/login` | Se connecter à un compte Octomind |
| `/share` | Envoyer le journal de session et afficher l’URL de partage renvoyée |
| `/analyze` | Ouvrir la session dans la visionneuse web en local, sans envoi |
| `/copy [SCOPE]` | Copier la dernière réponse, ou une portée : `last`, `assistant`, `user`, `all` |
| `/model [MODEL]` | Afficher ou changer le modèle (exécution + fichier de session) |
| `/role [ROLE]` | Afficher ou changer le rôle |
| `/effort [LEVEL]` | Afficher ou régler le niveau de raisonnement (exécution + fichier de session) |
| `/loglevel [LEVEL]` | Régler le niveau de journalisation (exécution seulement) |
| `/context [FILTER]` | Examiner le contexte de la conversation |
| `/reply [N\|WORDS]` | Commencer le prompt suivant par la citation d’une réponse antérieure de l’assistant, pour y répondre point par point |
| `/done [INSTRUCTIONS]` | Forcer la compression du contexte |
| `/image [PATH]` | Joindre une image (depuis un chemin ou le presse-papiers) |
| `/video [PATH]` | Joindre une vidéo |
| `/mcp [ACTION]` | Examiner les serveurs et outils MCP |
| `/run [COMMAND] [INPUT...]` | Lancer une commande personnalisée de la configuration `[[commands]]` |
| `/prompt [NAME]` | Injecter un gabarit de prompt de la configuration `[[prompts]]` |
| `/plan [show]` | Afficher le plan structuré courant |
| `/skill [NAME\|PAGE\|PATTERN]` | Lister ou activer/désactiver des compétences |
| `/schedule [SUBCOMMAND]` | Planifier un message injecté plus tard ou récurrent |
| `/workflow [NAME [INPUT...]]` | Lister les workflows de taps, afficher la définition de l’un (nom seul) ou en lancer un avec le reste de la ligne comme saisie |

Les commandes qu’enregistre un [plugin](../usage/14-supervisor.fr.md) (par exemple `/learning` de Besydr) sont listées après
cette table ; voir [Commandes des plugins](#commands-from-plugins).

## Prise en charge par transport

Chaque commande du résumé atteint le distributeur partagé par la saisie CLI, les prompts ACP ou
`_octomind/command`, et les messages WebSocket `type: "command"`. La table ci-dessous liste les exceptions à un comportement identique ;
toutes les autres commandes exécutent leur gestionnaire partagé sur le serveur et renvoient sa sortie typée. La CLI affiche cette
sortie en texte de terminal. Les prompts ACP l’envoient en texte JSON dans un message d’agent ; les extensions ACP renvoient `success`,
`output` et `error`. WebSocket renvoie `status.data` avec `command_type`. Une sortie traitée peut elle-même contenir une erreur
ou `success: false` ; examinez-la, pas seulement l’enveloppe de transport.

| Commandes | CLI | ACP | Commande WebSocket |
|---|---|---|---|
| `/exit`, `/quit` | Quitte la boucle. | Texte de demande de sortie / `{ "action": "exit" }` ; la session reste enregistrée. | Enregistre et retire la session ; la connexion reste ouverte. |
| `/new [TITLE]` | Réinitialise une session neuve. | Définit un nouveau nom et renvoie une demande de sortie ; utilisez la création de session ACP pour une conversation neuve. | Définit un nouveau nom, enregistre et retire la session ; créez une autre session pour continuer. |
| `/clear` | Le moteur de rendu efface le terminal. | Renvoie un succès ; le client décide comment effacer l’interface. | Renvoie un succès ; le client décide comment effacer l’interface. |
| `/copy`, `/image`, `/video` | Utilisent le presse-papiers et les fichiers locaux. | Utilisent le presse-papiers et les fichiers de l’hôte de l’agent, pas ceux du client. | Utilisent le presse-papiers et les fichiers de l’hôte du serveur, pas ceux du navigateur. |
| `/reply [N\|WORDS]` | Commence le prompt suivant par la citation. | Renvoie la citation en texte JSON / `output`. | Renvoie la citation dans `status.data`. |
| `/done [INSTRUCTIONS]` | Compresse, puis traite les instructions fournies. | La voie du prompt poursuit avec les instructions ; l’extension ne fait que compresser et ne renvoie aucune sortie. | Statut de compression, puis traite les args joints comme un message. |
| `/analyze` | Affiche l’URL du pont en loopback. | L’URL pointe vers le loopback de l’hôte de l’agent. | L’URL pointe vers le loopback de l’hôte du serveur. |

La découverte ACP annonce exactement les commandes que le distributeur route (`build_available_commands()` est
vérifiée contre `COMMANDS` dans `acp/agent_tests.rs`), un client peut donc se fier à la liste annoncée, qui comprend
`/reply`, `/new`, `/rename`, `/status`, `/share`, `/analyze` et `/workflow`. Les commandes des plugins connectés sont
annoncées aussi, une fois que le plugin a répondu à sa négociation.

Pour une session existante dont l’ID est `demo`, voici des enveloppes de commande complètes :

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

Remplacez `demo` par l’ID renvoyé à la création de la session. ACP inclut la barre oblique ; WebSocket l’ajoute. Voir [Protocole
ACP](../integration/02-acp-protocol.fr.md) et [Serveur WebSocket](../integration/01-websocket-server.fr.md) pour la
connexion et la création de session.

## Configurer la session courante

### `/model [MODEL]`

Afficher ou changer le modèle courant. Sans argument, affiche le modèle courant. Avec argument, passe au modèle indiqué
au format `provider:model`. Le changement vaut **à l’exécution et dans le fichier de session** ; il ne modifie pas votre configuration
globale.

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

Afficher ou changer le rôle courant. Sans argument, affiche le rôle courant.

L’argument est soit :

- un **nom de rôle** défini dans les `[[roles]]` de votre configuration (validé d’emblée ; un nom inconnu est refusé avec `Invalid role`), soit
- un **nom d’agent de tap** (par exemple `developer`), qui résout le manifeste, les espaces réservés INPUT/ENV et les scripts de dépendances. Un rôle de votre configuration du même nom l’emporte.

En cas de succès, la session est enregistrée ; en cas d’échec, le rôle précédent et le profil de modèle résolu complet sont restaurés.

```text
/role developer
/role assistant
```

> La configuration par défaut livre les rôles `task_refiner`, `task_researcher` et `reduce`. `developer` et `assistant` ci-dessus sont des agents de tap.

### `/effort [LEVEL]`

Afficher ou changer le niveau de raisonnement. Sans argument, affiche le niveau courant. Avec argument, règle le niveau
sur l’un de : `low`, `medium`, `high`, `xhigh`, `max`. Le changement est **enregistré dans le fichier de session** (pas la configuration globale) et
est ignoré par les modèles sans raisonnement.

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

Sans argument, affiche le niveau courant et les options valides. Avec argument, change le niveau de journalisation. Options : `none`,
`info`, `debug`. C’est **à l’exécution seulement** : jamais écrit sur le disque.

```text
/loglevel debug
```

La sortie de débogage privilégie un événement compact par réponse de fournisseur, mise à jour d’usage et distribution d’outil. Les paramètres d’outils sont
sérialisés sur une ligne et plafonnés à 200 tokens ; les transitions d’animation courantes et les réponses brutes complètes des fournisseurs ne sont pas
affichées.

## Gestion des sessions

### `/help`

Afficher les 30 commandes intégrées avec leurs descriptions, les commandes `/run` personnalisées et les commandes des plugins connectés dans leur propre
section `plugin`.

```text
/help
```

### `/exit` / `/quit`

Quitter la session courante. `/quit` est un alias de `/exit`.

```text
/quit
```

### `/list [PAGE]`

Lister les noms, titres, dates de création, modèles, totaux de tokens, coûts et marques de session courante des sessions enregistrées. Les pages
contiennent 15 sessions ; la valeur par défaut est 1. Zéro, une page invalide ou hors limites renvoient une erreur.

```text
/list 1
```

### `/new [TITLE]`

- `/new` (sans argument) crée une **nouvelle** session avec un nom généré au même format que `octomind run` : `YYMMDD-basename-HHMM-sessionN`.
- `/new <title...>` crée une nouvelle session et définit le titre donné (comme `/rename`). Le titre peut contenir des espaces (tous les arguments sont joints).

Cette commande n’affiche **pas** les informations de la session courante ; utilisez [`/info`](#info) pour cela.

```text
/new Authentication review
```

### `/rename [TITLE]`

Définir le titre d’affichage de la session courante. Les arguments sont joints par des espaces. `/rename` sans titre l’efface ;
le nom de session sous-jacent et le nom du fichier journal ne changent pas.

```text
/rename Authentication review
/rename
```

### `/clear`

Effacer l’écran du terminal.

```text
/clear
```

## Informations et suivi

### `/status [agents [ID]|monitors|jobs]`

La seule surface d’activité des processus pour la session courante. Les anciennes commandes `/agents` et `/monitor` ont été
retirées.

| Usage | Description |
|-------|-------------|
| `/status` | Vue concise des seuls éléments actifs : agents, jobs MCP en arrière-plan et moniteurs de commandes |
| `/status agents` | Vue complète des agents : travail en cours plus exécutions de tap enregistrées terminées, échouées, annulées et non rattachées ; conserve les données de modèle, tokens, cache et coût quand elles existent |
| `/status agents <id>` | Fiche détaillée d’une exécution de tap |
| `/status monitors` | Configuration complète et temps écoulé des moniteurs de commandes actifs |
| `/status jobs` | État complet en direct et sortie bornée des jobs actifs adossés à des ressources MCP |

Les exécutions de tap portent une comptabilité d’usage en direct ou persistée. `jobs` est commun à tous les serveurs MCP : un
outil doit renvoyer un `ResourceLink` standard depuis un serveur qui annonce la capacité standard `resources.subscribe`,
car seul un tel serveur peut signaler qu’un job est terminé. Les liens d’autres serveurs sont de simples références et
ne sont pas suivis. Octomind conserve le serveur d’origine et traite l’URI comme opaque. La vue complète des jobs fait un
appel `resources/read` borné par ressource active. L’achèvement reste piloté par événements via `resources/updated` et est
injecté automatiquement.

Tout l’état de statut est local au processus et limité à la session. Un processus repris ne peut pas se rattacher au travail du processus
précédent.

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

Afficher des statistiques de session complètes :

- usage de tokens (entrée, sortie, en cache, raisonnement)
- coût total et coût du modèle principal, enregistrés séparément et préservés à la reprise
- ce que cette session a consommé sur les 24 dernières heures, les 7 derniers jours et le mois civil en cours (heure locale) : coût total et
  du modèle principal et tokens du modèle principal, lus dans les relevés d’utilisation du journal de session. Le terminal montre
  le coût et les tokens d’entrée, de sortie et de lecture de cache. Les autres clients reçoivent `usage_windows` avec `last_24h`, `last_7d` et
  `this_month`, chacun contenant `cost` et `main_cost` en dollars américains (`main_cost` vaut `null` s’il est inconnu) et
  `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`
- l’historique enregistré des agents de tap et l’utilisation rapportée ; les exécutions passées sans descripteur actif sont montrées comme non rattachées
- les économies de cache (tokens et estimation comptable)
- les statistiques de compression (s’il y a eu compression)
- un bloc par plugin connecté, avec les lignes libellé et valeur que rapporte le plugin. Besydr y montre ses contrôles, ses leçons
  et son coût ; voir [la documentation de Besydr](https://besydr.com/docs).
- un bloc `supervisor` avec la ventilation des coûts propre au plugin, quand un plugin en rapporte une
- les informations sur le modèle

```text
/info
```

Les anciennes sessions qui n’ont jamais enregistré de coût distinct du modèle principal l’affichent comme inconnu.
Les reçus structurés de tap retrouvent les ID d’exécutions passées même après la compression du contexte ;
les fichiers des sessions enfants disponibles fournissent leur usage. Charger ou consulter l’historique des agents
n’ajoute pas leur coût au total de session une seconde fois.

### `/report`

Générer un rapport d’utilisation de la session avec une ventilation par requête : coût, appels d’outils, temps de tâche, d’IA et d’outils, et le
temps humain (`human`) et l’énergie (`DHE`) estimés que chaque requête vous a coûtés. Une ligne où un gros diff a été approuvé plus vite
qu’il ne peut être lu est marquée `⚠ rubber-stamp`. La ligne de synthèse montre les heures de feuille de temps, l’énergie face au budget quotidien de 4 DHE
et les éventuels avertissements.

`/report day`, `/report week` et `/report month` additionnent le temps humain et l’énergie des sessions CLI interactives depuis
minuit, le lundi ou le 1er du mois, en heure locale, avec des totaux par projet. `day` liste chaque session ; `week` et `month` listent
chaque jour avec ses projets, en marquant les jours au-delà du budget d’énergie. Les sessions qui se chevauchent sont réparties au lieu d’être comptées
deux fois. Ajoutez `here` pour ne compter que le projet courant.

```text
/report
/report day
/report week here
/report month
```

Voir [Temps humain et énergie](../usage/05-sessions.fr.md#human-time-and-energy) pour le fonctionnement de l’estimation et la façon de
la calibrer.

### `/usage`

Afficher les fenêtres de dépense, le stockage et l’utilisation réseau du compte Octomind connecté. Ce sont des informations de compte ;
`/info` est la comptabilité locale de la session courante. Sans connexion, la commande renvoie un état non connecté normal
au lieu d’échouer.

```text
/usage
```

### `/login`

Démarrer la connexion à Octomind confirmée dans le navigateur. Dans les clients de type ACP, elle renvoie aussitôt l’URL de vérification et le code
tout en interrogeant en arrière-plan ; un processus déjà connecté signale le compte sans lancer un autre
flux. À l’achèvement, l’identifiant OctoHub stocké utilisé par `octohub:auto` est mis à jour.

```text
/login
```

### `/share`

Envoyer le journal JSONL de la session courante au point d’accès de partage et afficher l’URL de partage renvoyée, qui pointe vers la visionneuse web
(`octomind.run/r/<id>`). Le contenu envoyé est le journal JSONL enregistré, avec les messages, l’activité des outils et
la comptabilité.

La CLI **n’ouvre pas** l’URL automatiquement ; vous choisissez de cliquer ou non.

```text
/share
```

La sortie contient l’`url` et l’`id` de partage renvoyés par le serveur ; leurs valeurs sont attribuées par le service de partage.

Surcharges d’environnement :

- `OCTOMIND_SHARE_URL` : pointer `/share` et `/analyze` vers un autre hôte (défaut `https://octomind.run`). Ne l’utilisez que pour viser une instance auto-hébergée ou un serveur de développement local.

### `/analyze`

Ouvrir la session courante dans la visionneuse web **sans rien envoyer**. Un petit serveur HTTP écoute sur `127.0.0.1` sur
un port aléatoire ; l’URL affichée pointe vers `octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`, le navigateur récupère donc le
JSONL directement depuis votre machine.

Le pont :

- n’écoute que sur le loopback : injoignable depuis d’autres machines,
- protège les requêtes de données de session par un token de 24 caractères propre à chaque invocation (réutilisable tant que ce pont vit), envoyé dans l’en-tête `X-Bridge-Token`,
- coupe le pont précédent quand `/analyze` est relancé (port et token neufs à chaque fois),
- s’éteint avec le processus `octomind` : aucun état persistant et aucun envoi.

```text
/analyze
```

La sortie comprend l’`url` de la visionneuse, le `port` de loopback aléatoire et un token en sortie structurée. Ouvrez l’URL affichée sur
la même machine qu’Octomind.

Utilisez `/analyze` pour une revue éphémère et privée d’une session en cours ; utilisez `/share` quand vous voulez un lien à envoyer à
quelqu’un.

## Gestion du contexte

### `/context [FILTER]`

Voir le contexte de session (historique des messages). Filtres :

- `all` : tous les messages
- `assistant` : seulement les messages de l’assistant
- `user` : seulement les messages de l’utilisateur
- `tool` : seulement les messages de rôle `tool` ; les messages d’appel d’outil de l’assistant exigent `assistant` ou `all`
- `large` : seulement les messages dont le contenu dépasse 1000 octets

Une valeur de filtre non reconnue renvoie une erreur qui liste les filtres valides.

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

Citer une réponse antérieure de l’assistant pour y répondre point par point. Une réponse est tout message d’assistant non vide,
y compris la prose d’un message qui a aussi appelé des outils ; les appels d’outils et leurs sorties ne sont jamais cités. Les réponses sont
numérotées de la plus récente à la plus ancienne :

| Forme | Cite |
|------|--------|
| `/reply` | La dernière réponse (défaut) |
| `/reply N` | La N-ième réponse la plus récente ; `1` est la dernière |
| `/reply WORDS` | La dernière réponse contenant tous les mots, quels que soient la casse et l’ordre |

La CLI commence le prompt suivant par la réponse en citation markdown (`> ` devant chaque ligne, un `>` nu pour les lignes
vides) suivie d’une ligne vide. Supprimez les lignes citées inutiles, tapez votre réponse en dessous et appuyez sur Entrée ;
Ctrl+C abandonne le brouillon. Un numéro inconnu, ou des mots qu’aucune réponse ne contient, renvoient une erreur. Les autres clients reçoivent
`command_type: "reply"` avec `number`, `timestamp` (secondes Unix), `lines` et le texte `quote` ; rien n’est prérempli
pour eux.

Choisir dans la CLI :

- Appuyez sur Tab après `/reply ` pour un menu des réponses, les plus récentes d’abord. Chaque ligne ressemble à la réponse : quand elle a été envoyée, sa
  longueur et son début en une ligne, par exemple `4m ago    14 lines  You're right — I can launch…`. Des mots tapés
  filtrent par contenu, des chiffres par numéro de réponse. Choisir une ligne laisse `/reply N` dans le prompt ; appuyez sur Entrée
  pour la citer.
- Tapez `>` au début d’une ligne de prompt pour citer des lignes isolées. Un menu liste les lignes distinctes de toutes les
  réponses, les plus récentes d’abord, chacune précédée de l’âge de sa réponse ; des mots tapés le resserrent, et les 50 premières correspondances sont montrées. Les lignes
  vides et les lignes de délimitation de code sont omises. Choisir une ligne insère `> ligne` et passe à une nouvelle ligne, un autre `>`
  cite donc la suivante. Un `>` tapé en milieu de ligne, comme dans `->` ou `a > b`, reste du texte.
- Tant qu’un menu a des correspondances, Entrée prend l’entrée surlignée. Échap ferme le menu.

Les lignes citées sont estompées dans le prompt et dans le message envoyé.

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

Forcer la compression du contexte de conversation **en contournant tous les seuils, délais et garde-fous de coût automatiques**, puis prévenir
les plugins connectés que la session repart. Utilisez-la pour récupérer du contexte à la main après une unité de travail.

- La compression forcée ne préserve aucune compétence injectée, y compris celles chargées par l’environnement.
- Avant de replier quoi que ce soit, octomind envoie un avis aux plugins connectés ; après un repli réussi, il redémarre la session du plugin. Octomind n’extrait plus lui-même de leçons ; voir [Apprentissage](../usage/13-learning.fr.md).
- Elle ne touche **pas** au plan actif et ne fait pas de commit automatique.

```text
/done
/done Now review the error handling.
```

## Médias

### `/image [PATH]`

Joindre une image pour l’analyse par l’IA. Avec un chemin, joint le fichier image à ce chemin ; sans chemin, joint une image
du presse-papiers (sans effet s’il n’en contient pas). Exige un modèle capable de vision.

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

Joindre une vidéo pour l’analyse par l’IA. Exige un modèle capable de vidéo. Sans chemin, elle renvoie un état non joint après
vérification de la prise en charge par le modèle. Les deux commandes de médias signalent l’état de la pièce jointe, le chemin et toute erreur ; la pièce part avec
votre message suivant.

```text
/video demo.mp4
```

### `/copy [SCOPE]`

Copier du texte de session dans le presse-papiers. Sans argument, copie telle quelle la dernière réponse de l’assistant. Une portée choisit
davantage de la session et le présente en blocs étiquetés en markdown, dans l’ordre de la session :

| Portée | Copie |
|-------|--------|
| `last` | La dernière réponse de l’assistant (défaut) |
| `assistant` | Tous les messages de l’assistant |
| `user` | Tous les messages de l’utilisateur |
| `all` | Les messages de l’utilisateur et de l’assistant, entrelacés |

Les appels d’outils, leurs résultats et les injections gérées par le système ne sont jamais copiés. Renvoie le succès et la longueur en octets, ou
`copied: false` quand la portée ne sélectionne rien ou que le presse-papiers de l’hôte est indisponible. Une portée inconnue renvoie une erreur
listant les valides.

```text
/copy
/copy all
```

## MCP et outils

### `/mcp [ACTION]`

Examiner les serveurs MCP et leurs outils. La commande de session `/mcp` ne peut ni ajouter, ni activer, ni désactiver, ni retirer des serveurs ; elle a exactement ces six sous-commandes :

| Action | Description |
|--------|-------------|
| `/mcp` ou `/mcp info` | Défaut : état des serveurs plus outils avec courtes descriptions |
| `/mcp list` | Noms d’outils groupés par serveur |
| `/mcp full` | Détails complets des outils, paramètres compris |
| `/mcp health` | Vérifier maintenant chaque serveur externe du rôle actif. Redémarre un serveur stdio mort et reconnecte un serveur HTTP sans connexion vivante, avec le même délai et la même limite d’échecs que le moniteur en arrière-plan |
| `/mcp dump` | Afficher en bloc tous les outils avec nom, description et schémas de paramètres |
| `/mcp validate` | Valider les schémas de paramètres des outils |

Toute autre sous-commande renvoie `Invalid MCP subcommand`.

> La gestion des serveurs à l’exécution (ajouter, activer, désactiver, retirer) se fait par l’**outil MCP** `mcp` (que le modèle peut appeler), pas par cette commande slash.

```text
/mcp full
/mcp health
/mcp validate
```

## Commandes

### `/run [COMMAND] [INPUT...]`

Exécuter une commande personnalisée définie dans la section de configuration `[[commands]]`. Sans argument, liste les commandes disponibles au
rôle courant. Le texte facultatif qui suit est la saisie ; sinon la commande utilise le dernier vrai message de tâche de l’utilisateur. Renvoie le
nom de la commande, l’état d’exécution et le résultat.

Avant d’exécuter, `/run` effectue les contrôles de dépense de session et de requête. Un contrôle interactif de limite de session peut demander
s’il faut continuer ; un refus, une limite de requête dépassée ou une erreur de contrôle empêchent l’exécution.

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> Les **workflows à plusieurs étapes** sont disponibles depuis le shell avec `octomind workflow <file.toml>` et dans une session avec `/workflow <name> <input>` pour les workflows de taps. Voir [Workflows](../usage/09-workflows.fr.md) pour les deux points d’entrée.

### `/prompt [NAME]`

Injecter dans la boîte de réception de la session un gabarit de prompt défini dans la section de configuration `[[prompts]]` ; il est livré
**tel quel** comme message utilisateur à l’itération suivante de la boucle. Sans argument, liste les prompts disponibles. Il n’y a actuellement
aucune substitution de variables dans les gabarits.

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

Afficher le plan de tâches structuré géré à l’exécution.

| Usage | Description |
|-------|-------------|
| `/plan` ou `/plan show` | Afficher le plan courant avec la progression et les connaissances critiques conservées par la compression |

**Note** : `/plan` ne fait qu’afficher. Le modèle n’a pas d’outil de plan. Un plan n’existe que lorsqu’un plugin le crée, le fait avancer,
le révise ou le termine ; sans plugin, `/plan` indique qu’il n’y a pas de plan.

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

Parcourir à la main les compétences de tous les agents de tap installés. Activez ou désactivez une compétence de tap d’un autre espace de noms avec
son `namespace/name` listé ; cela charge les instructions seulement. L’activation automatique et le préchargement au démarrage restent
limités au propriétaire. Voir [Compétences](../usage/15-skills.fr.md).

| Usage | Description |
|-------|-------------|
| `/skill` | Lister toutes les compétences (actives d’abord, puis par ordre alphabétique), 15 par page |
| `/skill <name>` | Activer ou désactiver une compétence par son nom listé. Un nom inconnu renvoie `Skill not found`. |
| `/skill <namespace>/<name>` | Activer ou désactiver une compétence de tap d’un autre espace de noms en mode instructions seules. |
| `/skill <page>` | Afficher la page N de la liste |
| `/skill *pattern*` | Filtrer les compétences par motif glob |
| `/skill *pattern* <page>` | Afficher la page N de la liste filtrée |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

Utilisez le nom exact d’une compétence listée pour l’activer ou la désactiver, par exemple :

```text
/skill code-review
```

Cet exemple exige que `code-review` figure dans votre liste de compétences.

### `/schedule [SUBCOMMAND] [ARGS]`

Contrôle direct de l’outil MCP intégré `schedule` : planifier un message à injecter comme message utilisateur plus tard
ou à la prochaine inactivité. Mêmes opérations que l’outil MCP, mais pilotées depuis la saisie. Voir [Tâches
planifiées](../use-cases/07-scheduled-tasks.fr.md) pour le cas d’usage plus large.

| Usage | Description |
|-------|-------------|
| `/schedule` ou `/schedule list` | Lister les entrées en attente avec ID, heures de déclenchement et compte à rebours |
| `/schedule remove <id>` | Annuler une entrée planifiée (alias : `rm`, `delete`, `del`) |
| `/schedule add message="<text>"` | Planifier un déclenchement unique à la prochaine inactivité (défaut `when="idle"`) |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | Planifier une nouvelle entrée |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | Modifier une entrée existante (utilisez `every="none"` pour effacer une répétition) |
| `/schedule help` ou `/schedule ?` | Afficher l’usage en ligne |
| `/schedule message="Check progress"` | Raccourci de `add` ; un `key=value` initial implique l’ajout. |

Les jetons key=value acceptent les guillemets à la shell, les valeurs de plusieurs mots fonctionnent donc : `when="in 1h 30m"`, `message='hello world'`.
Formats `when` gérés : `idle` (à la prochaine inactivité : aucun tap ni job en arrière-plan en cours), `now` (immédiatement),
relatif (`in 5m`, `in 1h30m`, `in 90s`), heure du jour (`15:30`, `3:30pm`, `9am` ; demain si passée) ou absolu
(`2030-03-30 15:30`). `every` accepte `idle` (à chaque inactivité) ou la même syntaxe de durée que `when` relatif
(`10m`, `1h`, `1h30m`). Quand `when` et `every` sont tous deux omis à `add`, `when` vaut `idle`.

Exemples :

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

Remplacez `abc12345` par un ID renvoyé par `/schedule list`. La réponse de planification contient un ID ou un message d’erreur pour
chaque opération ; les entrées vivent dans le processus et la session courants.

## Commandes des plugins

Un plugin peut enregistrer des commandes slash à sa connexion. Elles apparaissent dans `/help` sous une section `plugin` et dans la
liste de commandes que reçoivent les clients ACP. Une commande de plugin du même nom qu’une intégrée l’emporte. Octomind envoie les arguments
au plugin et affiche le texte de sa réponse ; ce que fait la commande relève du plugin.

Avec le plugin Besydr par défaut, `/learning` liste, montre et supprime les leçons que Besydr a stockées et gère les
règles et compétences qu’il a générés (`/learning evolution`). Octomind n’a plus de `/learning` intégrée. Les
sous-commandes et leurs effets sont documentés par Besydr : [Apprentissage](https://besydr.com/docs/learning). Sans
plugin connecté, la commande n’existe pas.

Besydr enregistre aussi `/board`, qui montre les tableaux partagés du projet : `/board` liste les tableaux,
`/board <board>` liste ses entrées (`page <n>` pour les pages suivantes) et `/board <board> <id>` affiche des entrées en entier.

## Questions fréquentes

- **Pourquoi n’y a-t-il pas de `/learning` ?** La commande est fournie par le plugin Besydr, elle n’existe donc que tant que Besydr est
  connecté à la session. Voir [Apprentissage](../usage/13-learning.fr.md).
- **Pourquoi le média n’est-il pas encore envoyé ?** Les pièces jointes sont mises en file pour le message utilisateur suivant ; envoyez du texte après avoir joint.
- **Pourquoi copy ou analyze échouent-elles à distance ?** L’accès au presse-papiers et au loopback appartient à l’hôte d’Octomind. Utilisez
  l’interface de pièces jointes ou de presse-papiers de votre client, ou `/share` quand l’envoi du journal est voulu.
- **Pourquoi `/plan show` ne change-t-elle pas une tâche ?** Les arguments de plan sont ignorés : cette commande ne fait qu’afficher l’état d’exécution.
- **Pourquoi Entrée a-t-elle mis une ligne de réponse à la place de mon propre texte `>` ?** Tant que le menu `>` a des correspondances, Entrée prend la
  ligne surlignée. Appuyez sur Échap pour fermer d’abord le menu, puis Entrée envoie le message.
- **Pourquoi `/reply` ne remplit-elle pas la saisie de mon éditeur ?** Seul le prompt de la CLI est prérempli. Les clients ACP et WebSocket reçoivent
  la citation comme donnée et décident quoi en faire.

## Carte des sources

Inventaire : [commands.rs](../../src/session/chat/commands.rs). Distribution et variantes de sortie :
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs) ; les gestionnaires se trouvent à côté. Adaptateurs de
transport : [main_loop.rs](../../src/session/chat/session/main_loop.rs), [acp/commands.rs](../../src/acp/commands.rs),
[acp/agent.rs](../../src/acp/agent.rs), [websocket/server.rs](../../src/websocket/server.rs).

## Voir aussi

- [Référence de la CLI](01-cli-reference.fr.md)
- [Référence de configuration](03-config-reference.fr.md)
- [Variables d’environnement](04-environment-variables.fr.md)
- [Guide de l’apprentissage](../usage/13-learning.fr.md)
