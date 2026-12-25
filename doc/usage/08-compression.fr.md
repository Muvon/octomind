# Compression du contexte et gestion de la fenêtre de contexte

Configurez et examinez la compression du contexte, qui gère la fenêtre des longues sessions Octomind par des replis
automatiques et limites de tâches. Un repli est une passe de compression. Ce guide explique aussi le contexte conservé et la
récupération des archives.

## Pour commencer

La compression est activée par défaut à `120000` tokens. Démarrez une session et examinez son contexte avec `/info` ; utilisez `/done`
quand vous terminez une tâche et voulez compresser son historique avant la suivante :

```bash
octomind run
```

```text
/info
/done
/info
```

## Vue d’ensemble

Quand les sessions grossissent, les coûts en tokens montent et les fenêtres de contexte se remplissent. Le système de compression :

1. surveille l’utilisation de tokens par rapport à des seuils configurables
2. décide si compresser ferait économiser de l’argent (économie tenant compte du cache)
3. déverse les échanges anciens dans un résumé généré par IA tout en réinjectant l’intention la plus récente
4. conserve les connaissances critiques d’une compression à l’autre

Deux fonctions complètent la compression automatique :

- **Le plafond de contexte** : le plus bas de `max_session_tokens_threshold` (configuration racine, défaut `300000`) et de la fenêtre utilisable
  du modèle de session ; atteindre sa marge de sécurité demande un repli forcé (voir [Le plafond strict](#le-plafond-strict)).
- **Le maintien du cache** : un sous-système optionnel qui garde le cache de prompt chaud pendant les temps morts (voir [Maintien du
  cache](#configurer-le-maintien-du-cache)).

## Configuration

```toml
# Root config field — the user half of the hard compression ceiling (0 = model window only)
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000

# The baseline compression trigger, in absolute tokens (0 = compression disabled).
# Depth is NOT configured — it is computed per cycle from the measured session
# growth rate and the context ceiling.
threshold = 120000
plan = true

[compression.model]
name = "openai:gpt-5.6-luna"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

L’exemple utilise une surcharge explicite du modèle de compression ; le nom livré est `octohub:auto`.

| Champ | Défaut livré | Rôle |
|-------|-----------------|---------|
| `compression.threshold` | `120000` | Déclencheur automatique souple ; `0` désactive le repli automatique |
| `compression.idle` | `true` | Compresser avant un nouveau message quand le cache de prompts a expiré et que cela économise de l’argent |
| `compression.plan` | `true` | Envisager une fois un repli anticipé quand un plugin fait passer un plan existant à sa tâche suivante |
| `compression.knowledge_retention` | `25` | Nombre maximal d’entrées de connaissances critiques conservées |
| `compression.analysis_findings_max_tokens` | `6000` | Budget des résultats conservés ; `0` désactive ce canal |
| `compression.attention.enabled` | `false` | Activer les résumés PACT attribués |
| `compression.attention.validator` | `true` | Valider l’attribution des résumés |
| `compression.attention.telemetry` | `true` | Écrire les diagnostics locaux de compression |
| `compression.attention.governance.enabled` | `true` | Préserver et vérifier le contexte de gouvernance géré à l’exécution |
| `compression.attention.governance.verify_hash` | `true` | Vérifier la gouvernance avant de valider un repli |

L’achèvement d’un plan est un indice de moment, pas un ordre de repli : les contrôles normaux de coût, de délai et de sécurité s’appliquent toujours.
Un terminal interactif affiche un avis quand ce contrôle anticipé tourne ; l’avis ne signifie pas qu’un repli a eu lieu.
Démarrer, réviser ou terminer un plan ne demande pas de compression. Mettez `plan = false` pour garder la
politique automatique habituelle sans cet indice ; cela ne change pas la façon dont le plugin gère les plans.

Pour activer les résumés PACT attribués, placez ces tables après les champs scalaires de `[compression]` ; remplacez les tables existantes
au lieu de définir deux fois la même :

```toml
[compression.attention]
enabled = true
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Voir [Référence de configuration](../reference/03-config-reference.fr.md#compression) pour tous les champs.

## Modèle de compression

Octomind a deux usages de modèle persistants : le principal `[model]` et
`[compression.model]`. Le profil de compression fait à la fois la décision de compression et la génération du résumé ; ce n’est pas
un troisième usage. Le profil livré utilise `octohub:auto`, et les champs de surcharge omis héritent de `[model]`.

## Configurer le maintien du cache

Quand vous vous éloignez après la réponse de l’IA, ou pendant qu’un long outil tourne, le TTL du cache de prompt s’écoule et le tour suivant
peut manquer le cache. Le maintien du cache envoie des pings de préchauffage (`max_tokens: 0`, lecture de cache seulement, aucune sortie) contre un
instantané figé de la conversation. Placez ce champ racine avant tout en-tête de table :

```toml
cache_keepalive_enabled = true  # opt in; shipped default is false
```

- Seuls les modèles dont le fournisseur renvoie une politique de maintien reçoivent des pings ; les autres sont sautés.
- Via `octohub:`, le hub décide voie par voie : un ping ne va qu’au fournisseur qui a servi la conversation, et une
  voie (un chemin vers un fournisseur de modèles) qui ne peut pas être préchauffée répond par une réponse à zéro lecture et zéro coût, ce qui met fin au maintien. Exige
  octohub >= 0.16.3.
- L’**intervalle des pings vaut 0,9 × le TTL du marqueur de cache le plus récent** (270 s pour le cache de conversation de 5 min), ce n’est pas une
  valeur de configuration.
- Le nombre de pings d’une attente est tarifé, pas fixé par la configuration. Un ping coûte une lecture du cache du prompt ; laisser
  expirer le cache coûte une réécriture de la fin de la conversation (les outils et le prompt système restent chauds sur leur cache d’1 h).
  Le n-ième ping n’est envoyé que tant que la probabilité que l’attente se termine dans l’intervalle suivant dépasse coût du ping / réécriture
  évitée. Cette probabilité est apprise par session d’après ses propres attentes (réponses, travail en arrière-plan : exécutions de tap, jobs shell ou d’agents,
  et exécutions d’outils, chacun séparément, les attentes récentes pesant le plus, les attentes écourtées par sortie ou déconnexion comprises).
  Les pings ne dépassent jamais la plus longue attente de ce genre vue ; la première plus longue paie une réécriture et étend
  le record. Chaque budget reste dans la borne du « ski rental » `(cache_write − cache_read) / cache_read × tail share` ;
  tant que trois attentes d’un genre n’ont pas été mesurées, il est plafonné à deux pings.
- Un réveil planifié connu est couvert exactement quand c’est abordable.
- Aucun ping n’est envoyé quand la requête suivante compressera ou élaguera la conversation de toute façon : le prompt en cache ne serait pas
  relu.
- Un ping qui manque le cache arrête le maintien.
- Un ping que le fournisseur limite en débit (HTTP 429) arrête le maintien pour cette attente : le quota est partagé avec les vraies
  requêtes.
- Les pings ne partent que si l’instantané a réellement un message en cache (sinon il n’y a rien à garder chaud).
- Chaque ping est facturé au seul coût de la session ; il ne compte ni comme appel d’API ni comme tokens de prompt.
- `/info` montre les pings envoyés, leur coût et le dernier budget avec sa base (démarrage à froid, appris, réveil connu,
  préfixe remplacé).

## Suivi

Utilisez `/info` pour voir les statistiques de compression. Valeurs d’illustration après trois replis :

```text
compression
  runs               3 · 3 conversation
  messages removed   128
  tokens saved       45,000
  avg ratio          81.8%
```

- `runs` : nombre total, ventilé par genre de compression (montré seulement s’il dépasse 0).
- `messages removed` : cumul des messages vidés par toutes les compressions.
- `tokens saved` : cumul des tokens récupérés.
- `avg ratio` : une heuristique saturante, `tokens_saved / (tokens_saved + 10000)` affichée en pourcentage, pas un ratio de compression
  littéral.

Quand c’est disponible, le bloc indique aussi les tokens d’entrée et de sortie du modèle de compression, son débit et son coût. Il n’indique pas
d’économies monétaires ; des tokens économisés ne prouvent pas à eux seuls qu’un repli a fait économiser de l’argent.

## Ajuster la compression

Partez du seuil livré. Si les résumés interrompent trop souvent un contexte utile, augmentez-le dans votre configuration :

```toml
[compression]
threshold = 100000
```

Le plafond de la fenêtre du modèle limite toujours la marge disponible. Pour désactiver les replis automatiques d’un workflow à sessions courtes :

```toml
[compression]
threshold = 0
```

`/done` reste disponible à la main. Le contrôle final du plafond de contexte peut toujours refuser une requête trop grande.

## Dépannage

**La compression ne se déclenche pas :**

- Vérifiez que `compression.threshold` n’est pas nul et qu’il est réellement dépassé.
- Un `max_session_tokens_threshold` à zéro retire le plafond configuré ; la fenêtre utilisable du modèle s’applique toujours.
- Utilisez `/info` pour comparer le compte de tokens actuel à vos seuils.

**La compression est trop agressive :**

- Augmentez `compression.threshold` ; la profondeur de compression est calculée et il n’y a pas de clé `target_ratio`.

**La compression ne réduit pas le contexte répété :**

- Revoyez le profil `[compression.model]` s’il produit de mauvais résumés
- Augmentez les seuils pour compresser moins souvent

**Le contexte dépasse encore le plafond :** le moteur d’exécution plafonne les résultats d’outils stockés trop gros avant de payer un repli et
revérifie le contexte matérialisé avant de l’envoyer. Une requête courante protégée peut tout de même être trop grande. Raccourcissez
cette requête, réduisez la sortie des outils ou choisissez un modèle au contexte utilisable plus grand ; relever le seuil souple n’y changera rien.

```text
/info
/loglevel debug
```

Les journaux de débogage expliquent l’éligibilité à la ligne de déclenchement, la faisabilité et l’économie des replis ; `/info` montre les résultats cumulés.

## Référence de la compression

### Déclencheurs fondés sur les tokens

La compression devient éligible quand le contexte complet (messages + prompt système + définitions d’outils + marge de sécurité) dépasse
la **ligne de déclenchement** : `compression.threshold`, abaissée automatiquement quand la fenêtre du modèle est petite, pour qu’au moins 5
appels d’API de croissance mesurée tiennent encore sous le plafond.

La compression après inactivité n’attend pas la ligne de déclenchement. Quand vous envoyez un message après l’expiration du cache de prompts du
modèle de la session, Octomind compresse d’abord si cela économise de l’argent. `compression.idle = false` ou `threshold = 0` désactive ce comportement.

**Profondeur calculée.** La profondeur de chaque compression n’est pas configurée. Le contrôleur choisit la cible de tokens après compression
directement d’après la dynamique mesurée de la session :

```text
target_after = fire_line − runway × growth
```

- `growth` : croissance mesurée du contexte complet par appel d’API depuis le dernier point de contrôle de compression, résultats d’outils et
  injections d’exécution compris ; avant le premier repli, la croissance sur toute la vie avec la croissance de sortie comme plancher
- `runway` : l’échelle autonome par tour, `5 × 2^consecutive_compressions`

La cible est bornée entre les tailles atteignables la plus profonde et la plus douce (le ratio déduit reste toujours dans **[2.0, 16.0]**)
et doit tomber au moins 5 appels de croissance sous la ligne de déclenchement : une compression qui se redéclencherait aussitôt est refusée
avant tout appel payant. L’effet : une session intense (forte croissance, longue autonomie prévue) compresse en profondeur et s’achète une longue période
calme ; une session qui s’achève peut recevoir un repli plus doux.

(La compression forcée par `/done` saute le contrôleur et utilise le 2,0x fixe le plus doux : c’est une limite de tâche, il n’y a donc
aucune dynamique à projeter sur la suivante ; voir [Compression forcée ou
automatique](#compression-forcée-ou-automatique).)

### Le plafond strict

Le plafond de contexte est le plus bas de `max_session_tokens_threshold` (configuration racine, défaut `300000`) et de la fenêtre physique
du modèle de session moins le budget de complétion réservé (`max_tokens`). Avec la compression automatique activée, un repli
est **forcé** une marge d’autonomie plus tôt (quand le compte du contexte complet plus 5 appels de croissance mesurée atteint le
plafond ; la marge s’applique une fois au moins 5 appels mesurés depuis le dernier repli, sinon seul le plafond
nu compte), de sorte que les tours suivants ne puissent pas déborder la fenêtre. Un repli forcé contourne le filtre d’amortissement, le
délai après échec et le veto du modèle de compression, tourne en ligne et utilise le ratio autorisé le plus profond (**16,0x**). Si l’appel
de repli échoue lui-même dans la marge, l’erreur remonte sur la requête au lieu d’être réessayée tour après tour.

### Ligne de déclenchement et autonomie adaptatives

Dans un tour autonome, chaque compression réussie incrémente `consecutive_compressions`. La ligne de déclenchement souple
suit `ceiling − (ceiling − threshold) × 0.75^k` (chaque repli ajoute un quart de la place restante sous le plafond
strict), tandis que l’autonomie calme souhaitée suit `5 × 2^k` appels d’API : 5, 10, 20, 40, etc. Un vrai nouveau tour utilisateur
remet `k` à zéro ; `/done` forcé aussi après le repli. Les refus payés posent un délai sans relever la ligne.

Avant d’appliquer le plafond, la ligne est relevée au moins au dernier repère d’après compression plus cinq appels de
croissance mesurée. Le plafond peut la ramener sous le seuil configuré. Si la plage est vide ou que même un repli `16.0x`
ne peut atterrir utilement sous la ligne, la source revient sans appel de compression payant. Un repli en arrière-plan refusé, échoué,
annulé ou écarté pose séparément `fold_cooldown_until_call` pour la durée d’une marge d’autonomie ; le plafond strict
contourne ce délai.

### Filtre d’amortissement

Derrière la ligne de déclenchement, un repli doit économiser plus qu’il ne coûte. Il y a deux cas :

- **Vraie limite de tour** (entre un message utilisateur et son premier appel d’API) : après les contrôles d’éligibilité et de faisabilité,
  le filtre économique accepte le repli sans exiger d’amortissement.
- **En cours de tour** : le repli doit être amorti sur le travail que prévoit le rythme propre de la session.

```text
expected_calls = (median_calls_per_turn − calls_this_turn)⁺ + median_calls_per_turn × turns_seen
                 (never below calls_this_turn; first turn: calls_this_turn)
fold iff expected_calls ≥ runway
     and (current − target_after) × cache_read × expected_calls
         ≥ sent × folder_input + summary × folder_output + target_after × cache_write
```

- `median_calls_per_turn` vient des 16 derniers vrais tours terminés (`turn_call_counts`) ; `turns_seen` est le
  nombre de tours enregistrés dans cet historique borné, utilisé comme estimation du travail futur.
- `runway` est l’échelle autonome (5, 10, 20… par repli consécutif dans le tour), chaque repli supplémentaire d’un même tour exige donc un
  horizon prévu plus long.
- La ligne de déclenchement est elle-même une échelle par tour vers le plafond : le k-ième repli consécutif réussi la laisse
  à `ceiling − (ceiling − threshold) × 0.75^k`, plafonnée à une marge de sécurité sous le plafond ; un seul long tour obtient donc
  120k → 165k → 199k → 224k de place sous un plafond de 300k au lieu de replier à nouveau à la même marque. Un vrai tour utilisateur
  remet le niveau à zéro.
- Le calcul d’amortissement utilise la comptabilité du fournisseur quand elle existe, et sinon des poids internes prudents.
- `sent` est estimé à 45 % de la plage compressible ; `summary` à cette plage divisée par 16, plafonnée par
  le budget de sortie du modèle de compression quand il n’est pas nul.

Ces estimations guident les replis en cours de tour ; elles ne savent pas combien d’appels la tâche demandera vraiment.

### Replis en arrière-plan

Un repli automatique hors de la marge du plafond ne bloque pas l’agent. Le prompt est construit à partir de la plage vidée, l’appel
décision + résumé tourne dans une tâche lancée à part et l’agent continue de travailler ; le résumé est appliqué à une limite
de tour ultérieure, et seulement à la plage exacte dont il vient (une empreinte du contenu des messages vidés ; une plage
changée écarte le résumé). Un seul repli est en cours à la fois.

- **Fin de tour** : un repli terminé est appliqué avant l’enregistrement de la session, en remplacement seulement, jamais en poursuite automatique. Un repli encore
  en cours reste en attente et est recueilli au tour suivant ; la fin de tour ne l’attend jamais. Quand une exécution unique se termine avant,
  Octomind confie le repli à un processus enfant pour qu’une reprise ultérieure puisse le recueillir.
- **Marge du plafond** : un repli en attente est attendu et son résultat appliqué sans veto ; s’il n’y en a pas, le
  déclenchement tourne en ligne et forcé (voir [Le plafond strict](#le-plafond-strict)).
- **Délai après échec** : un repli qui échoue, est annulé ou écarté suspend les tentatives non forcées pendant une marge d’autonomie, comptée en appels,
  (5, 10, 20… sur l’échelle) au lieu de réessayer au tour suivant. Un modèle de compression lent ou cassé a donc droit à
  une tentative par marge d’autonomie, jamais une par appel.

### Compression forcée ou automatique

La commande `/done` déclenche une **compression forcée**, qui se comporte autrement que la compression automatique :

| Comportement | Forcée (`/done`) | Automatique |
|----------|------------------|-----------|
| Délai après échec | Contourné | Appliqué hors de la marge du plafond |
| Filtre d’amortissement | Contourné | Appliqué hors de la marge du plafond |
| Contrôle de faisabilité (« ne passera pas sous le seuil ») | Contourné | Appliqué hors de la marge du plafond |
| Veto de l’IA | Forcé : l’IA ne peut pas refuser | L’IA peut refuser hors de la marge du plafond |
| Messages de conversation minimum | 3 | 5 en temps normal ; 3 si forcé par le plafond |
| Ratio de compression | Ratio fixe le plus doux, `2.0x` | Calculé d’après la croissance et l’autonomie, borné à `2.0x`–`16.0x` ; les replis au plafond strict utilisent `16.0x` |
| Compteur de replis consécutifs après succès | Remis à 0 | Incrémenté |
| But | Limite de session : table rase | Optimisation de coût en cours de session |

Notez que `/done` est **moins** agressif sur le ratio qu’une compression automatique sous forte pression : il utilise le ratio fixe le plus
doux (2,0x) sans ajustement adaptatif. Son caractère de « table rase » vient du contournement des filtres et de la remise à
zéro de `consecutive_compressions`, en enregistrant la taille réelle du contexte après compression, la tâche suivante démarre donc
sans dette de compression accumulée, pas d’un ratio plus élevé.

### Préservation des compétences

Les compétences injectées dans le contexte sont traitées différemment selon le déclencheur de compression :

| Déclencheur | Sort des compétences |
|---------|----------------------------|
| Automatique (seuil) | Toutes les compétences actives sont préservées : leur contenu reste en contexte |
| `/done` (forcé) | Aucune compétence injectée n’est préservée, y compris celles chargées par l’environnement |
| `skill(forget)` | Pas de compression immédiate : la compétence est retirée de la liste active et son contenu périmé est naturellement exclu à la compression automatique suivante |

**Pourquoi `/done` diffère :** il marque une limite de tâche. La suivante part d’un état compressé propre et n’active
ou n’injecte que les compétences dont elle a besoin.

**Pourquoi `skill(forget)` ne force pas la compression :** une compression immédiate est inutile. Le contenu de la compétence oubliée
disparaît naturellement à la compression automatique suivante puisqu’il n’est plus dans la liste active.

### Préservation du contexte

La sélection de la plage est structurelle. L’ancre gardée est le dernier message du préambule immuable juste avant le premier
message qui énonce une tâche ; le système, l’accueil et l’échafaudage `<instructions>` restent hors de la vidange, tandis que les anciennes tâches de l’utilisateur,
les résumés antérieurs et les anciennes enveloppes de continuation peuvent se replier dans le nouveau résumé.

La compression automatique préserve l’échange en cours octet pour octet. Quand une nouvelle demande de l’utilisateur est la plus récente, elle garde la
réponse précédente de l’assistant, cette demande et les messages de contrôle intermédiaires. En milieu de tâche, elle garde la dernière
étape de l’assistant et le trafic d’outils qui suit. `/done` est l’exception voulue et peut replier toute la limite de tâche.

La plage vidée est remplacée par les messages de compétences actives préservées, le résumé généré et, au besoin, une enveloppe de continuation
qui porte la réponse précédente exacte de l’assistant et la demande de l’utilisateur. Le résumé conserve les anciennes tâches et le
plan actif. La compression automatique normale exige au moins cinq messages de conversation dans la plage candidate ; les replis forcés
(dont `/done` et les replis au plafond) en exigent trois.

### Archive sans perte et rappel

Vous pouvez récupérer le texte compressé. Les messages vidés sont écrits dans des archives JSONL par session et (quand la mécanique
d’attention et de gouvernance PACT est active ; la gouvernance l’est par défaut) chaque vidange écrit aussi un index annexe d’**identifiants de blocs**
adressés par contenu (`b:<hex>`). Le résumé en cours cite plutôt des identifiants de session stables comme `block17`. Des replis
répétés réutilisent le même identifiant pour le même bloc ; le rappel vérifie tout de même le bloc sous-jacent et accepte les ID canoniques
des anciens résumés. L’archive et sa table de noms locale à la session restent sur le disque.

Avec l’**outil `recall`**, le modèle passe jusqu’à 2 ID de blocs cités par appel et obtient leur texte d’origine
avec les libellés de rôle (espaces de bord retirés). Le contenu rappelé arrive comme un résultat d’outil normal, ajouté à la
fin sans jamais réécrire l’historique, et est soumis au `mcp_response_tokens_threshold` global. Si la session n’a pas encore de registre
de blocs, ou qu’un ID est inconnu, l’outil renvoie une erreur au lieu de deviner ou de parcourir une archive non citée.

Par exemple, le modèle appelle `recall` avec un vrai ID de bloc copié du résumé courant :

```json
{"ids": ["block17"]}
```

L’ID d’exemple montre le format et doit être remplacé. Les archives vivent sous `sessions/archive/<session-name>/`, avec les messages
`<compression-id>.jsonl` et les annexes `.blocks.jsonl`. Avec l’attention et la gouvernance actives, les replis optionnels abandonnent
si la vérification de l’archive échoue ; les replis forcés peuvent continuer après un échec de stockage, le rappel étant indisponible pour ce
cycle. Un échec de vérification de la gouvernance n’est jamais contourné.

### Conservation des connaissances

Chaque compression peut extraire des connaissances critiques (décisions, contraintes, préférences). Les nouvelles entrées sont ajoutées et la
liste est élaguée en FIFO aux N plus récentes (réglable par `knowledge_retention`, défaut : 25) : les plus anciennes sont abandonnées
quand la limite est dépassée. Séparément, `analysis_findings_max_tokens` (défaut `6000`) borne les résultats conservés par
pertinence, récence et diversité ; `0` désactive ce canal.

**Apprentissage intermédiaire.** Octomind prévient chaque plugin avant qu’un repli abandonne des messages et après son application. Avec le plugin
Besydr, chaque compression automatique réussie peut lancer une extraction de leçons sur les messages d’avant le repli, les tours abandonnés servent donc encore à
apprendre, y compris dans une exécution autonome unique, qui n’a qu’un message utilisateur quelle que soit sa durée. C’est
asynchrone et ne bloque jamais la compression. Voir [Apprentissage](13-learning.fr.md).

## Références du code source

- [Défauts](../../config-templates/default.toml)
- [Déclencheur et replis en arrière-plan](../../src/session/chat/conversation_compression/mod.rs)
- [Calculs du contrôleur](../../src/session/chat/conversation_compression/decision.rs)
- [Archive et remplacement du contexte](../../src/session/chat/conversation_compression/apply.rs)
- [Politique de maintien](../../src/session/cache_keepalive.rs)

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Outils MCP et recall](07-mcp-tools.fr.md)
- [Apprentissage](13-learning.fr.md)
- [Efficacité en tokens](16-token-efficiency.fr.md)
