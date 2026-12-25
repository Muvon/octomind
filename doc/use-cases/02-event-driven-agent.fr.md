# Webhooks pilotés par événements : lancer un agent IA sur des événements GitHub

Utilisez ce guide pour relier des événements HTTP externes, comme des webhooks GitHub, à une session Octomind persistante qui exécute un
agent IA. Il couvre les scripts de webhooks, le démarrage du démon, les messages manuels et le dépannage de la livraison.

## Pour commencer

Les exemples shell exigent Bash, `jq` et un Octomind installé et authentifié. Démarrez dans le checkout que l’agent doit
examiner ; recevoir un webhook ne récupère ni ne met à jour ce checkout.

### Architecture

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

La **boîte de réception** est la file des événements en attente du démon. Quand un script de hook quitte avec 0 et une sortie non vide, ce stdout est
ajouté à la session comme **prochain message utilisateur** : l’IA y répond à son tour suivant, comme si vous l’aviez tapé
en interactif. Le démon traite chaque événement externe comme un tour utilisateur distinct quand il arrive en tête de file.

## Écrire un script de hook

Créez `hooks/github-push.sh` dans le checkout avec le contenu ci-dessous :

```bash
mkdir -p hooks
```

Le **code de sortie** du script décide de ce qui se passe :

- **Sortie 0 avec stdout non vide** — le stdout, débarrassé des espaces en début et en fin, est injecté comme prochain message utilisateur (l’écouteur répond `200
  ok`).
- **Sortie 0 avec stdout vide** — rien n’est injecté ; l’écouteur répond `204 No Content`.
- **Sortie non nulle** — rien n’est injecté ; l’écouteur répond `500` et journalise le stderr du script au niveau erreur.

Pour un événement volontairement ignoré, quittez avec `0` sans rien afficher afin que l’expéditeur reçoive `204`. Réservez la sortie
non nulle aux vrais échecs du script, qui renvoient `500` et peuvent déclencher la politique de nouvelle tentative ou d’alerte de l’expéditeur.

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

Rendez-le exécutable :

```bash
chmod +x ./hooks/github-push.sh
```

## Configurer le hook

Ajoutez ce bloc à un fichier `.toml` du répertoire de configuration d’Octomind : `$OCTOMIND_DATA_DIR/config` s’il est remplacé, sinon
`~/.local/share/octomind/config` sous Linux/macOS ou `%LOCALAPPDATA%/octomind/config` sous Windows. Les chemins de scripts relatifs
se résolvent depuis le répertoire de travail du processus.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

Chaque hook a besoin d’un `name` **unique** et d’une adresse `bind` **unique**. `bind` doit être une IP numérique et un port (par exemple
`127.0.0.1:9876`), `script` doit être non vide et `timeout` entre 1 et 3600 secondes (30 par défaut). Octomind
les valide au démarrage et refuse de se lancer si une règle est violée. Un script activé doit exister, être un fichier et,
sous Unix, être exécutable.

## Démarrer le démon

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` garde une session non interactive en attente du travail de la boîte de réception. Utilisez `--format jsonl` pour une sortie lisible par machine.
Avec un stdin de terminal, vous pouvez omettre le prompt initial ; avec un stdin non terminal (y compris `/dev/null`), le démarrage exige un
prompt non vide, comme ci-dessus. `--name` est optionnel, mais donne aux expéditeurs un nom de session prévisible ; le réutiliser reprend
l’historique existant.

## Livrer un événement

Envoyez cet exemple local depuis un autre terminal. Une réponse `200` confirme la mise en file, pas l’achèvement de la revue par l’IA :

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

L’écouteur implémente un traitement HTTP POST simple ; il ne vérifie pas les signatures de webhooks et ne fournit pas TLS. Pour un expéditeur
externe, placez l’authentification et TLS dans votre proxy d’entrée et transmettez les requêtes vérifiées à cet écouteur loopback. Le
script reçoit les en-têtes de requête si vous y implémentez la vérification de l’expéditeur.

### Plusieurs hooks

Vous pouvez activer plusieurs hooks configurés en répétant `--hook`. Par exemple, ajoutez un second écouteur utilisant le même
script (gardez une seule fois le bloc `github-push` ci-dessus) :

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

Arrêtez le premier démon avant de démarrer celui-ci, car les deux activent l’écouteur sur le port 9876 :

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### Injecter des messages à la main

En plus des webhooks, vous pouvez injecter des messages directement :

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` se connecte à la session en marche par un socket Unix propre à la session (`<run_dir>/<stem>.sock`, les noms longs
étant raccourcis et hachés) ou, sous Windows, par un pipe nommé (`\\.\pipe\octomind-<name>`). Cela ne marche que **tant qu’un démon ou une session
de ce nom est vivant** ; sans session de ce nom, la commande échoue avec `no running session named '<name>'`. Le message
doit être non vide, et `send` lit en retour `ok` en cas de succès ou une chaîne d’erreur. (Vous pouvez passer le message en argument
au lieu de le passer par stdin.) La CLI affiche un accusé d’envoi, pas la réponse de l’IA :

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

Sous Unix, `run_dir` vaut `$XDG_RUNTIME_DIR/octomind` s’il est défini, sinon le répertoire temporaire du système plus `octomind-<uid>`.
Il est local à l’hôte et ne se trouve pas sous `OCTOMIND_DATA_DIR`.

### Réagir au travail en arrière-plan

Les résultats des agents et taps en arrière-plan arrivent aussi par la boîte de réception ; voir [délégation
multi-agents](05-multi-agent-delegation.fr.md). Ce sont des suites gérées par le système, qui peuvent être regroupées. Les webhooks
et `send` portent des tours utilisateur distincts. Le JSONL émet un événement `injected` avec `source_kind`, `source_label`, `content` et
`session_id` pour chaque message de la boîte de réception.

## Questions fréquentes

- **Pourquoi le démarrage dit-il qu’aucune entrée n’a été fournie ?** Utilisez le prompt en pipe ci-dessus quand stdin n’est pas un terminal.
- **Pourquoi le hook échoue-t-il avant d’écouter ?** Vérifiez que le hook choisi existe, que le script est exécutable et que son
  port est libre. Seuls les hooks nommés par `--hook` sont activés.
- **Pourquoi le HTTP 200 est-il arrivé avant une revue ?** Il confirme que la sortie du script est entrée dans la boîte de réception en mémoire. Ce n’est pas
  un reçu de livraison durable ni un signal d’achèvement de l’IA ; les messages en attente ne survivent pas à la fin du processus.
- **Pourquoi un tour a-t-il échoué alors que le démon est resté en marche ?** Le démon journalise les échecs de réponse d’API et continue d’écouter ;
  les exécutions ponctuelles renvoient ces erreurs. Des erreurs de mise en place ou de préparation peuvent tout de même terminer le démon.
- **Où sont les fichiers modifiés ?** L’agent peut utiliser ses outils configurés sur le checkout local. Le webhook d’exemple ne
  fournit que des métadonnées et ne synchronise pas les fichiers sources.

## Environnement du script de hook

Votre script reçoit les détails de la requête dans des variables d’environnement :

| Variable | Exemple |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/` (quel que soit le chemin du POST de l’expéditeur) |
| `HOOK_QUERY` | `repo=foo&action=push` (chaîne de requête brute de l’URL, vide s’il n’y en a pas) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

L’écouteur sert tous les chemins (il exige seulement la méthode `POST`), `HOOK_PATH` reflète donc l’URL utilisée par
l’expéditeur. Chaque en-tête de requête à valeur décodable en texte est aussi exposé sous `HOOK_HEADER_<NAME>` (en majuscules,
tirets remplacés par des tirets bas).

Utilisez-les pour router différents types d’événements dans un seul script :

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## Réponses HTTP

L’écouteur renvoie un code d’état que l’expéditeur du webhook peut utiliser pour sa logique de nouvelles tentatives et de santé :

| État | Signification |
|--------|---------|
| `200` | Script sorti avec 0 et de la sortie ; message injecté (corps `ok`) |
| `204` | Script sorti avec 0 et une sortie vide ; rien injecté |
| `400` | Le corps de la requête n’a pas pu être lu |
| `405` | La requête n’était pas un `POST` |
| `413` | Corps de requête de plus de 10 MiB ; le script n’est pas lancé |
| `500` | Script sorti avec un code non nul, ou échec de lancement ou erreur d’E/S |
| `504` | Script au-delà de son `timeout` |

Une sortie non nulle du script renvoie `500` à l’expéditeur (corps `Script error (exit N)`) et journalise le stderr du script au niveau
erreur : un 500 visible chez votre fournisseur de webhooks signifie donc en général que le script de hook a échoué ou a abandonné volontairement, pas qu’Octomind
est tombé.

## Voir aussi

- [Référence de la CLI](../reference/01-cli-reference.fr.md)
- [Hooks personnalisés](09-custom-hooks.fr.md)
- [Délégation multi-agents](05-multi-agent-delegation.fr.md)
