# Tâches d’agent IA planifiées et messages programmés

Utilisez l’outil intégré `schedule` ou la commande `/schedule` pour des rappels, des vérifications périodiques et du travail de suivi dans une session
en cours. Ce guide couvre la planification interactive, le fonctionnement en démon et la reprise des planifications enregistrées.

## Pour commencer

Démarrez une session interactive et ajoutez directement un rappel :

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

Les rôles CLI interactifs reçoivent toujours les outils `schedule` et `monitor` du serveur `orchestration`. Les sessions non interactives, ACP
et WebSocket utilisent leurs attributions de rôle normales ; le rôle `assistant` du modèle inclut `orchestration:*`.
`/schedule` s’adresse directement au planificateur, sans que l’IA ait à appeler un outil.

Pour l’outil de l’IA, `command="add"` exige `message`. Omettre à la fois `when` et `every` donne un déclenchement unique à la prochaine
inactivité. Un `every` temporel, comme `"10m"`, exige aussi `when` pour fixer le premier déclenchement.

## Planifier un travail de suivi

Les transcriptions suivantes illustrent des prompts et des arguments d’outil de l’IA, pas des commandes shell littérales. Un message planifié
entre dans la boîte de réception de la session et est traité quand la boucle de réponse peut le faire ; il n’interrompt pas une réponse
du modèle en cours. Il conserve les métadonnées de source de planification et ne remplace pas la tâche humaine active.

### De base : déclenchement à la prochaine inactivité (par défaut)

La planification la plus simple n’a aucune heure : elle se déclenche dès que la session devient inactive (aucun tap, job de shell
détaché ou job d’agent en arrière-plan en cours) :

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### De base : rappels à heure fixe

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### Planification à une heure du jour

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

Si l’heure est déjà passée aujourd’hui, le déclenchement a lieu demain.

### Date et heure absolues

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### Répéter à chaque inactivité

Utilisez `every="idle"` pour un déclenchement à **chaque** inactivité, pas seulement la première :

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

La planification sur inactivité ne se combine pas avec une heure : passer un `when` temporel (par exemple `"in 5m"`) avec
`every="idle"`, ou un `every` temporel avec `when="idle"`, est refusé avec une erreur. Utilisez le mot-clé idle sur
les deux champs, ou omettez celui dont vous n’avez pas besoin.

### Vérifications récurrentes

Utilisez `every` pour une répétition native au lieu de demander au modèle de créer un nouveau déclenchement unique à chaque fois :

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

Le rôle a besoin d’outils capables d’inspecter votre service de CI. La planification fournit le message de suivi, pas ces outils.
Les répétitions gardent un ID stable et continuent jusqu’à leur suppression ou leur passage en déclenchement unique. Si le traitement prend du retard, le
déclenchement suivant saute les intervalles manqués au lieu de lancer une rafale de rattrapage. Mettez une condition d’arrêt dans toute tâche récurrente.

Pour la sortie d’un processus en direct, utilisez l’outil `monitor` au lieu d’un minuteur ; voir [Agent piloté par événements](02-event-driven-agent.fr.md).
Les jobs de shell détachés livrent déjà leur achèvement par la boîte de réception.

## Gérer les planifications

Utilisez les ID renvoyés par `list` ; ceux de cette transcription sont des exemples à remplacer par les vôtres.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### Contrôle direct : la commande slash `/schedule`

Les mêmes opérations sont disponibles comme commande de session, vous pouvez donc lister, ajouter, modifier et supprimer des planifications sans passer
par l’IA :

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

Les valeurs à plusieurs mots doivent être entre guillemets (`when="in 1h 30m"`, `message='hello world'`). Voir [Commandes de
session](../reference/02-session-commands.fr.md) pour la référence complète.

## Garder un démon en marche

Combinez avec le mode démon pour des workflows automatisés de longue durée. Si vous suivez le démarrage rapide, quittez la
session interactive avant de réutiliser son nom :

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

Envoyez-lui ensuite un message de mise en place par le socket de session avec `octomind send` :

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

L’IA peut ajouter une entrée avec `when="in 30m"` et `every="30m"`. Une session `--daemon` reste vivante quelle que soit la
file de planification, elle continue donc de déclencher indéfiniment. Voir [Démon et hooks](../integration/03-daemon-and-hooks.fr.md)
pour la façon dont `octomind send` atteint une session en marche.

## Persistance et questions fréquentes

**Les planifications tourneront-elles après la fermeture d’Octomind ?** Non. Les changements et déclenchements écrivent au mieux un `SCHEDULE_SNAPSHOT`
dans le journal `.jsonl.zst` compressé de la session. La reprise restaure le dernier instantané lisible, mais aucun travail ne tourne tant que le
processus est arrêté. Reprenez par le nom :

```bash
octomind run --resume project-monitor
```

**Pourquoi une exécution en pipe ne quitte-t-elle pas ?** Sans `--daemon`, une exécution non interactive attend tant que restent des planifications, moniteurs, exécutions de tap,
agents en arrière-plan ou jobs de shell détachés. Une planification récurrente peut donc la garder en vie indéfiniment.
Les sessions interactives et les démons restent vivants indépendamment de la file de planification. Supprimez les répétitions non voulues avec
l’ID donné par `/schedule` ou `schedule(command="list")`.

**Pourquoi `every="10m"` est-il refusé ?** Ajoutez `when="in 10m"` pour le premier déclenchement. Ne combinez pas une heure avec
`every="idle"`, ni `when="idle"` avec un intervalle temporel. Utilisez `24h` pour un jour ; `1d`, `1w` et `10min` sont invalides.

**Pourquoi une répétition sur inactivité relance-t-elle sans cesse ?** Elle peut se redéclencher après que sa propre réponse s’est terminée ; c’est une boucle autonome,
pas un minuteur. Supprimez-la ou utilisez `edit ... every="none"` pour ne laisser que son prochain déclenchement sur inactivité.

**Puis-je changer une entrée temporelle en entrée sur inactivité ?** Le gestionnaire `edit` actuel accepte des heures et des intervalles numériques,
mais ne change pas le mode de déclenchement et n’accepte pas `when="idle"`/`every="idle"`. Supprimez et recréez l’entrée :

```text
/schedule remove abc12345
/schedule add when="idle" message="Summarize the completed work"
```

**Quel fuseau horaire est utilisé ?** Le fuseau local du processus en marche. Une heure du jour passée est reportée au lendemain ; une
date et heure absolues passées sont déjà échues. Les heures locales qui ne peuvent pas être résolues de façon unique sont refusées.

ACP et WebSocket disposent aussi de moniteurs de planification et de boîte de réception qui livrent les entrées temporelles et sur inactivité. Gardez leur connexion de
session et leur processus en vie ; la planification n’est pas un service cron externe.

## Référence des formats horaires

| Format | Exemple | Description |
|--------|---------|-------------|
| Inactivité | `idle` | Se déclenche à la prochaine inactivité de la session (aucun tap, job de shell ou agent en cours) |
| Immédiat | `now` | Se déclenche au tic suivant du planificateur |
| Relatif | `in 5m` | Minutes à partir de maintenant |
| Relatif | `in 2h` | Heures à partir de maintenant |
| Relatif | `in 1h30m` | Heures et minutes combinées |
| Relatif | `in 90s` | Secondes à partir de maintenant |
| Relatif | `in 2h 30m 10s` | Combinaison complète (espaces optionnels) |
| Heure aujourd’hui | `9am` | Heure seule, format 12 heures (minutes et secondes à 0) |
| Heure aujourd’hui | `15:30` | Format 24 heures (demain si passée) |
| Heure aujourd’hui | `3:30pm` | Format 12 heures (demain si passée) |
| Absolu | `2030-03-30 15:30` | Date et heure exactes |

Les durées relatives n’acceptent que **h** (heures), **m** (minutes) et **s** (secondes), dans n’importe quelle combinaison (`90s`, `10m`,
`1h30m`, `2h 30m 10s`). Il n’y a pas d’unité jour ou semaine : `1d` est invalide.

Le champ `every` des entrées répétées utilise la même grammaire de durée `h`/`m`/`s` (par exemple `every="10m"`,
`every="1h30m"`) ; l’entrée se déclenche d’abord à `when`, puis se répète à cet intervalle. `every="idle"` se répète à chaque inactivité.

Implémentation : [commandes et livraison de la planification](../../src/mcp/orchestration/schedule/core.rs), [analyse du temps et
répétitions](../../src/mcp/orchestration/schedule/storage.rs) et [analyse de la commande
slash](../../src/session/chat/session/commands/schedule.rs).

## Voir aussi

- [Commandes de session](../reference/02-session-commands.fr.md)
- [Démon et hooks](../integration/03-daemon-and-hooks.fr.md)
- [Agent piloté par événements](02-event-driven-agent.fr.md)
- [Développement de longue durée](08-long-running-development.fr.md)
