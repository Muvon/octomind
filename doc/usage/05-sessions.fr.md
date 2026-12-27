# Sessions : reprendre et conserver les conversations d’agent

Démarrez, reprenez et examinez des conversations d’agent d’IA Octomind depuis le terminal, et gardez-les d’une
exécution à l’autre. Ce guide couvre aussi les exécutions par pipe, le fonctionnement en arrière-plan, les réglages enregistrés et les points d’entrée
pour les clients ACP et WebSocket.

## Démarrer des sessions

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

Sans argument, `octomind run` utilise le `default` configuré, soit `assistant`. Un nom désigne un rôle de votre
configuration, sinon un agent de tap de ce nom : `developer` démarre l’agent `developer`. Un rôle de votre configuration du même
nom qu’un agent de tap a la priorité. Un tag est `<namespace>`, l’agent de base d’un espace de noms (`developer`), ou
`<namespace>:<variant>`, une variante d’un tap privé (`acme:reviewer`) ; `<namespace>:default` est l’agent de base.

## Sessions en lecture seule

`octomind run <name> --readonly` (et `octomind acp <name> --readonly`) démarre une session où seuls les outils dont l’annotation MCP `readOnlyHint` est vraie sont proposés et peuvent tourner. Un outil sans indice compte comme modifiant, et les exécuteurs de shell déclarent `readOnlyHint: false`, la session n’a donc pas de shell. Elle ne peut pas déléguer, et `/run` et `/workflow` sont refusés. Les scripts que vous avez configurés tournent toujours : hooks, validateurs et pipes de garde-fous, scripts `validate` de compétences, et plugins. Le mode limite les outils que le modèle peut appeler, pas ces scripts. En mode code, seuls les outils en lecture seule sont au catalogue.

Le mode est fixé pour toute la session et restauré quand vous la reprenez, avec ou sans l’option. Passer `--readonly` en reprenant une session en écriture la rend en lecture seule à partir de là.

## Reprendre des sessions

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

Dans le sélecteur, appuyez sur Entrée pour reprendre la session sélectionnée. Échap quitte Octomind sans erreur, sans
démarrer de session, créer de journal de session ni envoyer de requête au modèle. S’il n’y a aucune session
enregistrée, `--resume` démarre directement une nouvelle session.

`--name feature-auth` reprend cette session si elle existe déjà. Sans tag explicite, une session reprise garde son
rôle enregistré ; un tag explicite choisit un autre rôle. `--resume-recent` cherche parmi les sessions du répertoire de travail
courant. `--resume` seul exige un terminal interactif ; les scripts doivent donner un nom de session.

Lister les sessions enregistrées, 15 par page :

```text
/list
/list 2
```

Démarrer une session neuve en pleine conversation :

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` donne à la nouvelle session un titre d’affichage. Pour renommer l’affichage de la session courante sans changer le nom
utilisé par `--resume` ou `send`, utilisez `/rename` ; sans argument, le titre est effacé :

```text
/rename Auth Refactor
/rename
```

## Formats de sortie

| Mode | Comportement |
|------|----------|
| Interactif (sans `--format`, TTY) | Session de terminal avec couleurs, markdown et animations |
| `--format plain` | Lit un prompt sur stdin et tourne en non interactif ; un stdin en pipe choisit le rendu non interactif |
| `--format jsonl` | Tourne en non interactif et émet toujours du JSON Lines structuré, TTY ou non. Idéal pour l’automatisation. |

Passez un prompt non vide par un pipe au lieu de le donner en argument positionnel :

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

Un stdin en pipe choisit aussi le mode non interactif sans `--format`. JSONL est un flux d’événements, pas un résultat JSON unique.
La détection du terminal en mode plain se fait sur stdin ; ce n’est pas une option qui retire les couleurs sans condition.

Pour des réponses finales contraintes par un schéma, voir [Sortie structurée](11-structured-output.fr.md) et ses exemples de `--schema`.

## Mode démon

Gardez une session en vie en arrière-plan pour que d’autres processus puissent y injecter des messages :

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

Envoyez-lui des messages avec `octomind send` :

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

Le `&` du shell met ce processus en arrière-plan ; `--daemon` le garde à l’écoute après un tour. Attendez la fin du démarrage avant
d’envoyer. Un `send` réussi accuse réception du message, pas l’achèvement du travail du modèle. Un stdin hors TTY doit
contenir un prompt même en mode démon ; `/dev/null` provoque une erreur de saisie vide.

Avec un stdin de terminal, `--daemon --format jsonl` peut démarrer sans prompt initial. `--daemon` sans `--format` sur un
terminal entre dans la saisie interactive. Pour un usage sans surveillance, préférez l’exemple par pipe ci-dessus.

Voir [Démon et hooks](../integration/03-daemon-and-hooks.fr.md) pour l’intégration des webhooks.

## Commandes de session

Octomind exécute les commandes slash qu’il connaît. Certaines, comme `/done`, `/run` et `/prompt`, peuvent appeler un modèle.
Dans la CLI, une commande inconnue part au modèle comme une saisie ordinaire. Voir la [Référence des commandes de
session](../reference/02-session-commands.fr.md) pour les arguments de chaque commande.

| Surface | Commandes et exemples concrets |
|---------|--------------------------------|
| Cycle de vie | `/help`, `/exit`, `/quit`, `/clear`, `/list 2`, `/new Auth Refactor`, `/rename Auth Refactor` |
| Suivi | `/status`, `/info`, `/report`, `/loglevel debug` |
| Modèle et comportement | `/model octohub:auto`, `/role assistant`, `/effort high`, `/prompt` |
| Contexte et compression | `/done`, `/context tool`, `/context large` |
| Répondre | `/reply`, `/reply 2`, `/reply parser fix`, `>` au début d’une ligne de prompt |
| Médias et presse-papiers | `/image screenshot.png`, `/video demo.mp4`, `/copy all` |
| Outils et plan | `/mcp`, `/run`, `/plan`, `/skill`, `/schedule` |
| Compte, apprentissage et consultation | `/usage`, `/login`, `/share`, `/analyze` ; avec le plugin Besydr aussi `/learning list` |

`/?` est un alias de `/help`.

`/status` est le tableau d’activité : la vue par défaut est concise et ne montre que les éléments actifs parmi les agents, les jobs MCP en arrière-plan et
les moniteurs de commandes. Utilisez `/status agents`, `/status monitors` ou `/status jobs` pour la vue complète d’une catégorie. L’état est
limité au processus et à la session en cours.

Par exemple, pour examiner les outils disponibles, le plan courant et l’activité en arrière-plan :

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`, `/prompt`, `/skill` et `/schedule` sans argument listent leurs entrées disponibles. `/plan` affiche le plan ;
seul un plugin peut le modifier. `/share` envoie le journal pour que vous puissiez le consulter via un lien. `/analyze` sert le journal depuis
localhost à la visionneuse du navigateur, rien n’est donc envoyé.

`/workflow` liste les workflows de taps ; `/workflow <name> <input>` en lance un : il appelle `octomind workflow <name> --format jsonl` avec la saisie sur stdin et renvoie la sortie de la dernière étape. Voir [Workflows](09-workflows.fr.md) pour le format de fichier et des exemples en CLI.

## Répondre à une partie d’une réponse

Utilisez `/reply` pour répondre point par point à une réponse antérieure de l’assistant. Votre prompt suivant commence par cette réponse en
citation markdown ; supprimez les lignes inutiles et tapez votre réponse en dessous :

```text
/reply
```

Le prompt contient alors, par exemple, une fois les lignes inutiles supprimées :

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` cite l’avant-dernière réponse, et `/reply parser fix` cite la dernière réponse contenant ces mots.
Appuyez sur Tab après `/reply ` pour choisir dans un menu : chaque ligne montre quand la réponse a été envoyée, sa longueur et son
début, vous choisissez donc par le contenu plutôt que par le numéro.

Pour citer des lignes isolées plutôt qu’une réponse entière, tapez `>` au début d’une ligne de prompt. Un menu liste les lignes des dernières
réponses, de la plus récente à la plus ancienne ; tapez des mots pour le resserrer et appuyez sur Entrée pour insérer la ligne surlignée. Tapez à nouveau `>` pour la
ligne suivante, puis écrivez votre réponse. Échap ferme le menu. Voir [`/reply`](../reference/02-session-commands.fr.md#reply-nwords)
pour le comportement complet.

## Suivi des coûts

Suivez l’utilisation de tokens et la dépense :

```text
/info
/report
```

`/info` montre :

- les comptes de tokens (entrée, sortie, en cache, raisonnement)
- le coût cumulé de la session ; `/report` donne la ventilation détaillée de l’usage
- le coût et les tokens consommés par la session sur les 24 dernières heures, les 7 derniers jours et le mois civil en cours
- les économies de cache estimées
- les moyennes de tokens par outil, par réponse, par requête (entrée) et par compression (chacune montrée seulement si non nulle)
- les statistiques de marqueurs de cache (marqueurs système, outils et contenu, tokens hors cache)
- les statistiques de compression (s’il y a eu compression)
- les durées des requêtes et des tours, plus un bloc de lignes de chaque plugin qui répond à la demande d’état

La ventilation des appels de modèles propre au plugin est aussi enregistrée avec le coût de la session, sous `supervisor_accounting`.

Modifiez ces clés racine avant tout en-tête de table pour fixer des seuils en USD (tous deux à `0.0` par défaut, désactivés) :

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

Le seuil de session demande à l’utilisateur d’un terminal s’il faut continuer et remet son point de contrôle à zéro en cas d’accord ; une saisie par pipe et
ACP/WebSocket refusent automatiquement. Le seuil de requête arrête la suite du travail de la requête courante. Ces contrôles utilisent la
dépense enregistrée, un appel au fournisseur peut donc franchir un seuil avant le contrôle suivant.

## Temps humain et énergie

`/report` estime aussi ce que la session *vous* a coûté : les heures de feuille de temps qu’elle a occupées et l’énergie mentale qu’elle a consommée.
`/report day`, `/report week` et `/report month` l’additionnent sur vos sessions CLI interactives depuis minuit, le lundi
ou le 1er du mois (heure locale), par jour et par projet ; ajoutez `here` pour ne compter que le projet courant.

```text
/report
/report day
/report week here
/report month
```

Par requête, `human` est le temps pendant lequel la requête vous a occupé, `DHE` son énergie en équivalents d’heure profonde (1 DHE est une heure
de programmation intense d’avant l’IA ; le budget quotidien est de 4 DHE), `lines` le nombre de lignes modifiées par son exécution et `read` la part du temps de
lecture que vous y avez consacrée avant votre message suivant (`unread` pour la dernière réponse). Les lignes sous le tableau répartissent votre
temps entre revue de code, dialogue et vérifications de comportement, et attente, et listent les avertissements.

### Pourquoi deux chiffres

Quand un agent écrit le code, votre travail passe de l’écriture à la spécification et à la revue, et le temps cesse d’être une bonne
mesure de l’effort : une heure de revue de la sortie d’un agent épuise plus qu’une heure de code à la main, et une heure d’attente d’un
agent épuise bien moins. Les feuilles de temps ont besoin des heures (**temps**) ; votre limite de charge a besoin de la dépense (**énergie**). Une journée peut
compter 8 heures alors que son énergie atteint le budget quotidien dès midi.

Les déclarations sur soi ne sont pas fiables ici (dans un essai randomisé, des développeurs étaient 19 % plus lents avec l’IA tout en se croyant
20 % plus rapides, METR 2025), les deux chiffres sont donc calculés depuis le journal de session au lieu d’être demandés.

### Comment le temps est estimé

Chaque vrai message utilisateur ouvre un tour. L’exécution de l’agent dure jusqu’à son dernier message d’assistant ou d’outil avant votre saisie
suivante ; les commandes slash et les messages système injectés ne sont pas des tours.

1. **Estimation du tour.** La lecture du texte visible de l’exécution précédente à 238 mots/min (Brysbaert 2019), la revue de ses lignes
   modifiées à 6,7 lignes/min, soit environ 400 lignes/h (Cohen 2006), et la frappe de votre saisie à 52 mots/min (Dhakal et al. 2018),
   plus `think_overhead_min`.
2. **Temps actif** avant une saisie : l’écart depuis la fin de l’exécution précédente, plafonné à `deliberation_factor` × l’estimation :
   un écart plus long signifie que vous étiez absent ou ailleurs, un court (saisie collée) reste court. La première saisie d’une
   session se mesure depuis son ouverture. Après la dernière exécution, la lecture de son texte est ajoutée (dès que
   vous lancez `/report` juste après la réponse) ; ses lignes modifiées restent `unread` jusqu’à votre message suivant.
3. **Chevauchement.** L’attention ne suit qu’un fil. Là où les intervalles actifs de sessions parallèles se chevauchent, ces minutes sont
   partagées à parts égales entre les sessions.
4. **Attente.** Le temps sans aucun intervalle actif pendant qu’une exécution est en cours compte comme attente, mais seulement pendant
   `attention_window_min` après votre dernière saisie dans cette session. Une longue exécution autonome vous coûte son lancement et sa
   revue, pas sa durée. Le temps sans l’un ni l’autre est inactif et non compté.

Le temps d’une session est ses minutes actives plus ses minutes d’attente, et le total du jour ne compte jamais une minute deux fois. Les périodes sont calculées
jour par jour, puisque le budget d’énergie et les avertissements sont quotidiens. Le projet est le nom de répertoire dans le nom de session
(`YYMMDD-<project>-HHMM-<id>`) ; une session démarrée avec un `--name` personnalisé est son propre projet.

### Revue de code ou vérification de comportement

Ce que vous lisez est mesuré, pas supposé. Le temps avant votre message suivant couvre d’abord la lecture du texte de l’agent,
la décision et la frappe (avec la marge `deliberation_factor`) ; seul le temps restant compte comme lecture du code modifié,
dans la limite des 400 lignes/h qu’elle demande. Une réponse courte après un gros changement est une **vérification de comportement** (vous faites confiance au résultat, le lancez
ou lisez le résumé) et montre un `read` faible ; une longue est une **revue de code** et montre jusqu’à 100 %. Vous savez laquelle vous
avez faite ; le rapport montre les deux parts côte à côte, et rien n’est signalé parce que vous avez choisi une vérification de comportement.

### Comment l’énergie est estimée

Les minutes de lecture de code pèsent `review_weight` ; le dialogue, la rédaction de spécifications et les vérifications de comportement pèsent 1 ; l’attente attentive pèse
`wait_weight`. Chaque bascule entre sessions parallèles sans pause de 10 minutes coûte `switch_cost_dhe`.

La revue pèse plus que l’écriture parce que valider une sortie est un travail de vigilance : la détection chute en 15 à 30 minutes, et
ce travail est exigeant et stressant plutôt que passif (Mackworth 1948 ; Warm, Parasuraman & Matthews 2008). Surveiller
un système automatisé est souvent plus dur que faire la tâche soi-même (Bainbridge 1983). L’IA générative déplace l’effort de
la production vers la vérification (Lee et al. 2025), la charge de vérification explique en partie le stress et la fatigue qui s’accumulent d’une
tâche à l’autre avec les assistants de code à IA (When Help Hurts, CHI 2026), et la supervision d’outils d’IA au-delà de ses capacités produit une
fatigue mentale particulière (« AI brain fry », Bedard et al. 2026).

Le budget de 4 DHE suit les quelque 4 heures par jour que des professionnels d’élite tiennent en pratique délibérée (Ericsson,
Krampe & Tesch-Römer 1993). Avec les poids par défaut, 1,5 h de rédaction de spécification plus 1,25 h de revue l’atteignent.

### Avertissements

| Avertissement | Affiché quand | Fondement |
|------|------------|-------|
| `rubber-stamp` (ligne) | Une exécution a modifié 50 lignes ou plus et votre message suivant est arrivé en moins de 30 % du temps nécessaire pour seulement lire le texte de l’agent et répondre | L’engagement envers la sortie de l’agent baisse au fil d’une tâche (Catalan et al. 2026) |
| Bloc profond | Intervalles actifs enchaînés sans pause de 10 minutes pendant plus de 90 minutes | Séances de revue de 60 à 90 minutes (Cohen 2006) ; des pauses de 10 minutes remettent à zéro l’accumulation de stress (Microsoft WorkLab 2021) |
| Budget dépassé | L’énergie dépasse 4 DHE | Ericsson, Krampe & Tesch-Römer 1993 |

Un rubber-stamp n’est pas une vérification de comportement : il signifie qu’un gros changement a été approuvé avant même que son résumé ait pu
être lu, et c’est là que la fatigue laisse passer des bugs.

### Calibrer

Les vitesses de lecture, de revue et de frappe et les seuils des avertissements sont des valeurs de recherche fixes. Les six clés `[timing]` (voir
[Référence de configuration](../reference/03-config-reference.fr.md#timing)) sont des hypothèses de départ à ajuster par personne :

1. Pendant 5 à 10 jours de travail, notez à la main le temps par tâche avec un chronomètre basculé à chaque changement de tâche, et relevez un
   score de fatigue en fin de journée (NASA-TLX, ou une note de 1 à 10).
2. Ajustez `think_overhead_min`, `deliberation_factor` et `attention_window_min` jusqu’à ce que les temps de session de `/report day`
   concordent avec vos notes ; visez une erreur médiane par tâche inférieure à 15 %.
3. Gardez le poids du dialogue et des spécifications à 1 et ajustez `review_weight`, `wait_weight` et `switch_cost_dhe` sur les scores
   de fatigue.

### Limites

- Le travail hors sessions (lecture de documentation, revue dans l’IDE, réunions) est invisible.
- Les lignes modifiées sont les lignes des modifications propres à l’agent telles qu’un éditeur à identifiants de ligne (`text_edit`, `batch_edit` d’octofs) les rapporte.
  Les diffs que l’agent ne fait que lire, comme `git diff` dans un shell, ne sont pas comptés, et les fichiers écrits par `shell` ou
  créés d’un bloc sont invisibles.
- Les vitesses de lecture et de frappe sont des moyennes de population ; du code complexe se lit à moins de 400 lignes/h.
- `/report day` ne compte que les sessions qu’un humain a menées depuis la CLI interactive. Les exécutions de tap, les étapes de workflows, les prompts uniques
  d’`octomind run` et les sessions ACP/WebSocket sont écartés parce que leurs prompts viennent souvent d’un autre agent ;
  cela écarte aussi une personne qui tape dans un éditeur ACP. Les sessions utilisées pour la dernière fois avant l’existence de ce marqueur sont aussi écartées.
- Les poids d’énergie sont des hypothèses, pas des mesures, et un seul chiffre fusionne la charge exécutive (revue, spécification) avec d’autres
  formes de fatigue.
- L’estimation est destinée à l’autoévaluation et aux usages d’équipe. Utilisée pour une surveillance à la minute, elle changerait les comportements
  et cesserait de mesurer ce qu’elle prétend mesurer.

### Références

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## Ajuster le modèle et le comportement

Quelques commandes changent les réglages à l’exécution sans toucher à votre configuration globale :

- `/model <provider:model>` change le modèle actif et **l’enregistre dans le fichier de session**, la reprise le restaure donc.
  Cela ne change pas votre configuration globale.
- `/effort <level>` règle l’effort de raisonnement de la session (`none`, `low`, `medium`, `high`, `xhigh`, `max`) et l’enregistre aussi
  dans le fichier de session. Il reflète le champ de configuration `reasoning_effort` et est ignoré par les modèles sans raisonnement. Voir
  [Configuration](03-configuration.fr.md).
- `/loglevel <none|info|debug>` change la verbosité des journaux pour la seule session en cours. Il n’est **jamais** enregistré dans le
  fichier de session ni la configuration globale.

```text
/model octohub:auto
/effort high
/loglevel debug
```

## Multimodal (vision)

Joignez des images pour l’analyse par l’IA :

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

Utilisez un chemin d’image existant. Avec une image copiée dans le presse-papiers du système, joignez-la sans chemin :

```text
/image
Describe this image.
```

Formats d’images pris en charge : PNG, JPEG, GIF, WebP. Les images de plus de 5 MiB sont refusées, et les images sont redimensionnées
automatiquement pour tenir dans 1568x1568.

Joindre des vidéos :

```text
/video demo.mp4
Summarize the actions in this video.
```

Utilisez un chemin de vidéo existant. `/video` exige un chemin ; sans argument, rien n’est joint après le contrôle de capacité du modèle.
Formats vidéo pris en charge : mp4, mov, avi, webm, mkv, m4v, 3gp. Les vidéos de plus de 100 MiB sont refusées. En interactif,
`Ctrl+V` peut aussi joindre un fichier vidéo copié ou une image du presse-papiers.

Les pièces jointes sont mises en file sur votre message **suivant** au lieu d’être envoyées aussitôt, et la prise en charge de la vision et de la vidéo dépend du
modèle actif. Utilisez `/model` pour vérifier ou passer à un modèle capable de vision.

## Gestion du contexte

Quand les sessions grossissent, gérez le contexte pour maîtriser les coûts :

| Commande | Effet |
|---------|--------|
| `/done` | Forcer la compression du contexte ; avec le plugin Besydr, lancer aussi l’extraction de leçons |
| `/context` | Voir le contexte courant (identique à `/context all`) |
| `/context all` | Afficher tous les messages |
| `/context assistant` | Seulement les messages de l’assistant |
| `/context user` | Seulement les messages de l’utilisateur |
| `/context tool` | Seulement les messages d’outils |
| `/context large` | Les messages dont le contenu dépasse 1000 octets UTF-8 |

Un filtre non reconnu renvoie une erreur qui liste les filtres valides.

La compression automatique tourne aussi quand les sessions grossissent. Voir [Compression](08-compression.fr.md).

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` contourne les seuils de compression automatique et garde la session ouverte. Avec le plugin Besydr, l’extraction de leçons tourne
en asynchrone sur la transcription d’avant compression ; la liste d’apprentissage peut ne pas se mettre à jour aussitôt.

## Instructions de projet

Voir [Configuration](03-configuration.fr.md#instructions-du-projet-et-variables-de-modèle) pour le chargeur d’`AGENTS.md` et un
exemple d’instructions de projet.

## Connecter un client ACP ou WebSocket

Configurez un client ACP pour lancer cette commande par stdio :

```bash
octomind acp developer --name editor-session
```

ACP crée les sessions quand le client les demande. Voir [Protocole ACP](../integration/02-acp-protocol.fr.md) pour le cycle de vie du
client. Pour démarrer un serveur WebSocket pour un client :

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

Les clients navigateur doivent avoir leur origine exacte autorisée, par exemple :

```bash
octomind server --allow-origin http://localhost:3000
```

Voir [Serveur WebSocket](../integration/01-websocket-server.fr.md) pour les charges JSON des sessions et des messages. La disponibilité des
commandes et les effets sur le cycle de vie dépendent du transport ; les transcriptions interactives de ce guide visent la CLI.

## Stockage des sessions

Les sessions sont stockées dans `~/.local/share/octomind/sessions/` (sous Windows, `%LOCALAPPDATA%\octomind\sessions\`). Chaque
session est un journal JSONL en ajout seul, compressé en zstd, nommé `<session_name>.jsonl.zst`. Chaque ligne est une trame zstd
indépendante enregistrant les messages de la conversation, les appels d’outils, les relevés de coût et de tokens et les marqueurs de compression : le fichier
grossit donc à mesure que la session continue au lieu d’être réécrit.

`OCTOMIND_DATA_DIR` change le répertoire de données parent. Les processus d’exécution, les moniteurs et les connexions MCP doivent être
réinitialisés au redémarrage ; enregistrer une conversation ne préserve pas les processus en cours.

`octomind run` et `/new` génèrent des noms comme `261226-project-1539-red-power` au format
`YYMMDD-<basename>-HHMM-<word>-<word>`. `basename` désigne le nom du répertoire de travail. Utilisez `--name` pour
choisir le nom. Les scripts peuvent passer à `--resume` le `session_id` renvoyé. Les anciens noms restent valides et
inchangés.

Pour sauvegarder ou déplacer des sessions, incluez `sessions/handles/` (les compteurs d’attribution) et `sessions/archive/`
(les messages archivés, les index et les tables de noms de blocs). Ce sont des états persistants, pas des caches jetables.

Pour examiner une session enregistrée, reprenez-la et ouvrez la visionneuse locale :

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

Si `zstd` est installé, décompressez le journal avant de le passer à des outils texte (chemin Unix par défaut) :

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## Dépannage

**Pourquoi la réponse s’est-elle arrêtée ?** Regardez `/info` pour la dépense enregistrée et `/status` pour le travail en cours. Pour annuler une
opération en cours, appuyez sur `Ctrl+C` ; pour quitter la saisie interactive, utilisez `/exit` ou `Ctrl+D`.

**Pourquoi `send` dit-il qu’aucune session ne tourne ?** Un fichier de session enregistré ne suffit pas. Démarrez ou reprenez d’abord la session
nommée, attendez l’initialisation, puis envoyez depuis la même machine et le même environnement d’exécution utilisateur.

**Pourquoi une pièce jointe est-elle refusée ?** Vérifiez le chemin, la taille et la prise en charge des images ou vidéos par le modèle actif. Joignez d’abord, puis envoyez
votre texte ; joindre seul ne demande pas de réponse.

## Voir aussi

- [Rôles](06-roles.fr.md)
- [Référence des commandes de session](../reference/02-session-commands.fr.md)
- [Compression](08-compression.fr.md)
- [Démon et hooks](../integration/03-daemon-and-hooks.fr.md)
