# Mode démon et hooks webhook : exécuter un agent IA en arrière-plan

Exécutez Octomind comme une session démon persistante qui réagit à des événements externes, avec `octomind send` ou des hooks webhook HTTP
pour mettre du travail en file. Ce guide s’adresse aux auteurs d’automatisations.

## Mode démon

Depuis un terminal, démarrez une session qui reste vivante après traitement et accepte des messages injectés :

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| Option | Rôle |
|------|---------|
| `--name` | Optionnelle. Sans elle, la session reçoit un nom généré automatiquement. Donnez un nom stable si vous voulez injecter des messages avec `octomind send`. |
| `--daemon` | Garde la session vivante après le premier tour, en attente de messages injectés. |
| `--format <plain\|jsonl>` | Choisit la sortie non interactive quand stdin est un terminal. `jsonl` est recommandé pour les consommateurs programmatiques ; `plain` marche aussi. |
| `--hook <NAME>` | Active un écouteur de webhook configuré. Répétable. |

`--daemon` prend effet dans la boucle non interactive. Une session est non interactive quand vous passez une valeur à `--format` ou
quand stdin n’est pas un TTY (`is_interactive_session = format.is_none() && stdin.is_terminal()`). Depuis un terminal,
passez donc `--format plain` ou `--format jsonl` ; avec un stdin en pipe, `--format` est optionnel.

Pour un pipeline, un service ou un job de shell en arrière-plan, fournissez un prompt initial non vide. Le processus lit stdin jusqu’à EOF
avant de démarrer les écouteurs ; `/dev/null` et les pipes vides échouent même avec `--daemon`. `--daemon` garde le processus vivant mais
ne le détache pas de votre terminal :

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

Quand vous avez fini avec ce processus en arrière-plan, arrêtez-le depuis le même shell :

```bash
kill -TERM "$ci_watcher_pid"
```

Sous Unix, SIGTERM nettoie les serveurs MCP et quitte avec le code 130. C’est une terminaison de processus, pas une demande de finir
le tour IA en cours ; elle peut laisser un fichier IPC à nettoyer à la prochaine liaison.

Sans `--daemon`, une exécution non interactive attend quand même les planifications, moniteurs, agents, jobs de shell détachés et
exécutions de tap en attente ; elle quitte une fois ce travail épuisé. Les échecs normaux d’appel au modèle sont signalés et le démon continue d’écouter,
mais des erreurs au démarrage ou d’autres erreurs propagées peuvent tout de même terminer le processus.

### Autres sessions de longue durée en arrière-plan

`octomind run --daemon` n’est pas le seul point d’entrée de longue durée : `octomind server` (WebSocket) et `octomind acp` exécutent aussi
des sessions persistantes. Mais ils vous joignent autrement :

- **`octomind server`** — un serveur WebSocket (voir [Serveur WebSocket](01-websocket-server.fr.md)). Les clients envoient des messages
  par la connexion WebSocket ; il n’y a ni socket d’injection ni prise en charge de `--hook`.

- **`octomind acp`** — la passerelle Agent Client Protocol. Le client ACP pilote la session par stdio ; `octomind acp`
  n’a pas d’option `--hook` et n’expose aucun socket `octomind send`.

Tous les points d’entrée partagent la même abstraction de boîte de réception interne, mais seul `octomind run` lie les écouteurs externes `octomind send`
et de webhooks `--hook` décrits ci-dessous.

Sous Unix, confirmez que le processus en marche est Octomind 0.80.2 ou plus récent ; les versions plus anciennes peuvent se terminer sur SIGHUP.
Après avoir enregistré la configuration, envoyez `kill -HUP <pid>` au processus démon. Le démon et tout tour en cours
continuent ; le prochain tour de la boîte de réception utilise les changements acceptés. Un rechargement refusé garde la dernière configuration acceptée, et
les changements de définitions de webhooks (`[[hooks]]`) exigent un redémarrage. Voir [rechargement de la configuration](../usage/03-configuration.fr.md#reload-a-running-process-unix).

### Envoyer des messages

Injectez un message dans une session en marche par son nom. Passez-le en argument ou par un pipe sur stdin :

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

Un envoi réussi confirme la mise en file, pas l’achèvement du traitement par l’IA ; lisez la sortie du démon pour la réponse. L’écouteur
répond sur le réseau par `ok\n` en cas de succès ou `error: ...\n` en cas d’échec ; la commande `send` renvoie un code non nul
quand elle reçoit une erreur. Si aucune session de ce nom ne tourne, `send` échoue tout de suite. Le point d’accès cité dans l’erreur
dépend de votre répertoire d’exécution et de votre ID utilisateur :

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### Points d’accès IPC

Chaque session en marche expose un point d’accès IPC par nom auquel `octomind send` se connecte :

| Plateforme | Point d’accès | Complément |
|----------|----------|-------|
| Unix (macOS/Linux) | Socket Unix à `$XDG_RUNTIME_DIR/octomind/<name>.sock` (repli : `<system tmp>/octomind-<uid>/<name>.sock`) | PID écrit dans `<name>.pid` |
| Windows | Pipe nommé `\\.\pipe\octomind-<name>` | — |

Les noms de sockets Unix longs sont raccourcis et suffixés d’un hachage pour tenir dans la limite de chemin de la plateforme ; `send` dérive le même
nom de fichier. Lancez l’expéditeur avec le même utilisateur du système et le même environnement d’exécution. `OCTOMIND_DATA_DIR` ne déplace pas
ces points d’accès locaux à l’hôte. Évitez deux processus `run` vivants avec le même nom de session.

Ces fichiers sont créés au démarrage de la session et nettoyés automatiquement à sa sortie (un socket périmé après un crash est retiré
à la liaison suivante). Les espaces au début et à la fin du message injecté sont retirés ; un message vide est refusé avec `error: empty message`.

## Hooks webhook

Des écouteurs de webhooks HTTP qui passent les charges utiles à des scripts et injectent la sortie dans la session.

### Configuration

L’exemple Bash suivant a besoin de `jq` et crée un script exécutable local. Lancez-le depuis le répertoire où vous
démarrerez le démon :

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

Ajoutez cette entrée à votre `config/config.toml` sous le répertoire de données d’Octomind (`OCTOMIND_DATA_DIR`, ou
`~/.local/share/octomind` sous macOS/Linux et `%LOCALAPPDATA%/octomind` sous Windows). Les chemins de scripts relatifs se résolvent depuis
le répertoire de lancement du processus ; utilisez un chemin absolu pour les déploiements en service.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| Champ | Type | Défaut | Description |
|-------|------|---------|-------------|
| `name` | string | obligatoire | Identifiant unique du hook (référencé par `--hook`). Doit être unique parmi les `[[hooks]]`. |
| `bind` | string | obligatoire | `address:port` de l’écouteur HTTP. Doit s’analyser comme une adresse de socket et être unique parmi les `[[hooks]]`. |
| `script` | string | obligatoire | Chemin du script exécutable |
| `timeout` | u64 | 30 | Délai du script en secondes (doit être > 0, max 3600) |

> **Validation au démarrage.** La validation de la configuration refuse les noms de hooks en double, les adresses de liaison en double, les
> adresses vides ou invalides et les délais hors de `1..=3600`. Quand un hook est activé, il est revalidé avant la liaison : l’adresse
> doit s’analyser, le script doit exister et être un fichier ordinaire, et sous Unix il doit être exécutable (`chmod +x`). Tout
> échec interrompt le démarrage de la session, un `chmod +x` manquant est donc une erreur au démarrage, pas une absence d’effet silencieuse.

### Activer les hooks

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

Pour activer deux écouteurs, ajoutez d’abord une autre entrée de configuration avec un nom et une adresse uniques :

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

Ces exemples de démarrage supposent un stdin de terminal. Pour un service en arrière-plan, utilisez le pipeline non vide montré plus haut. Seul
`run` démarre ces écouteurs ; voir la comparaison des transports ci-dessus.

### Interface des scripts

Seules les requêtes **POST** invoquent le script. Les requêtes non POST sont refusées avec `405` *avant* que le script soit lancé,
`HOOK_METHOD` (voir plus bas) vaut donc en pratique toujours `POST`.

Quand un POST arrive :

| Canal | Contenu |
|---------|---------|
| **stdin** | Corps brut de la requête HTTP |
| **stdout** | Message à injecter dans la session (en sortie 0) |
| **stderr** | Informations d’erreur (journalisées en sortie non nulle) |

**Codes de sortie :**

- `0` — succès. stdout est **élagué** (espaces de début et de fin retirés) et injecté comme message utilisateur. Si stdout
  est **vide après élagage, rien n’est injecté** et l’écouteur renvoie `204`, même en sortie 0.

- Non nul — échec. stderr est journalisé et l’écouteur renvoie `500`.

### Contrat de réponse HTTP

Les expéditeurs externes (GitHub, Slack, etc.) peuvent interpréter ces codes d’état :

| État | Signification |
|--------|---------|
| `200 ok` | Script réussi ; stdout élagué injecté dans la session |
| `204` | Script réussi mais sortie vide ; rien injecté |
| `400` | Échec de lecture du corps de la requête |
| `405` | Requête non POST refusée (script non lancé) |
| `500` | Le script n’a pas pu être lancé, a eu une erreur d’E/S ou a quitté avec un code non nul |
| `504` | Le script a dépassé `timeout` secondes et a été tué |

> **Déboguer « pourquoi mon message n’est-il pas injecté ? »** Si votre expéditeur journalise un `204`, le script a bien tourné mais n’a rien affiché
> (après élagage) : vérifiez qu’il émet bien un message. Un `405` signifie que la requête a atteint l’écouteur mais n’était pas
> un POST.

### Variables d’environnement

Disponibles dans les scripts de hooks :

| Variable | Description |
|----------|-------------|
| `HOOK_NAME` | Identifiant du hook |
| `HOOK_METHOD` | Méthode HTTP, toujours `POST` (les requêtes non POST n’atteignent jamais le script) |
| `HOOK_PATH` | Chemin de la requête |
| `HOOK_QUERY` | Chaîne de requête |
| `HOOK_CONTENT_TYPE` | En-tête Content-Type |
| `HOOK_SESSION` | Nom de la session |
| `HOOK_HEADER_*` | Chaque en-tête HTTP (en majuscules, tirets remplacés par des tirets bas) |

### Tester une charge utile de push GitHub

Avec le démon en marche, envoyez un événement de test local depuis un autre terminal :

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

Attendez un HTTP `200` avec `ok`, suivi d’un tour injecté dans la sortie du démon. Le script peut lire l’en-tête personnalisé sous
`HOOK_HEADER_X_GITHUB_EVENT`, le chemin sous `HOOK_PATH=/push` et la requête sous `HOOK_QUERY=source=local`. Tous les chemins
acceptent POST ; aucun filtre de route n’est configuré. L’écouteur ne valide pas les signatures de webhooks et ne fournit ni
TLS ni authentification. Cet exemple local ne fait aucune validation de signature ; ajoutez-la dans votre script ou votre proxy avant
d’accepter des événements distants. Le `200` du hook confirme la mise en file, pas l’achèvement du travail de l’IA.

## Boîte de réception unifiée

Tous les messages injectés passent par un système de boîte de réception unifiée. Chaque session a sa propre file isolée, avec prise en charge
des notifications asynchrones.

**Sources de messages :**

- **Schedule** — messages planifiés par l’outil `schedule`
- **Monitor** — lots de sortie bornés de l’outil `monitor`
- **BackgroundJob** — jobs de shell détachés terminés
- **TapRun** — jobs d’exécution de tap terminés
- **Skill** — activations de compétences qui exigent une injection de contenu
- **SkillValidator** — résultats de validation de compétences
- **Inject** — injection externe par `octomind send`
- **Webhook** — requêtes webhook HTTP
- **GuardrailHook** — sortie d’un script `[[hook]]` de garde-fou après résultat (voir
  [Garde-fous](../usage/18-guardrails.fr.md))

- **GuardValidator** — sortie d’un `[[validator]]` de garde-fou en fin de tour (voir [Garde-fous](../usage/18-guardrails.fr.md))

Aux limites de tour, la file se vide par l’avant. Des résultats consécutifs gérés par le système peuvent être regroupés en un tour IA ;
les injections assimilées à des messages humains (`send` et webhooks) ont chacune leur propre tour. Pendant un tour actif, le runtime peut consommer un
résultat système situé plus loin dans la file en laissant en attente de nouvelles tâches utilisateur. Les sorties répétées en attente d’un même
moniteur sont fusionnées et bornées, ce n’est donc pas un contrat FIFO strict d’un événement par tour.

## Questions fréquentes

| Symptôme | À vérifier |
|---------|---------------|
| `No input provided via stdin` | Passez en pipe un prompt initial non vide ; un stdin vide est refusé même pour un démon. |
| `send` ne trouve pas la session | Utilisez une session `run` vivante, le nom exact, le même utilisateur et le même répertoire d’exécution. |
| Le hook échoue au démarrage | Vérifiez le nom et l’adresse uniques, un script exécutable existant et un port libre. |
| HTTP `204` | Le script n’a émis que des espaces ou aucun stdout ; affichez le message à injecter. |
| HTTP `405` | Envoyez en POST, comme dans l’exemple `curl --data` ci-dessus. |
| HTTP `500` ou `504` | Examinez le stderr du script et le délai ; le délai couvre les E/S du script, pas l’envoi du corps de la requête. |
| HTTP `200`, mais pas encore de réponse de l’IA | Le message est en file ; examinez le flux du démon et le travail en cours. |

## Voir aussi

- [Options de run](../../src/commands/run.rs), [démarrage des écouteurs](../../src/session/chat/session/main_loop.rs) et [commande
  send](../../src/commands/send.rs).

- [Implémentation des hooks HTTP](../../src/session/webhook_listener.rs), [validation des hooks](../../src/config/validation.rs)
  et [regroupement de la boîte de réception](../../src/session/inbox.rs).

- [Hooks personnalisés](../use-cases/09-custom-hooks.fr.md) — plus d’exemples de scripts de hooks.
- [Serveur WebSocket](01-websocket-server.fr.md) — sessions à distance par WebSocket.
- [Protocole ACP](02-acp-protocol.fr.md) — sessions stdio et mises à jour de la boîte de réception en arrière-plan.
- [Garde-fous](../usage/18-guardrails.fr.md) — scripts de garde-fous, distincts des `[[hooks]]` HTTP.
