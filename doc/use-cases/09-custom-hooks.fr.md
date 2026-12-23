# Hooks personnalisés : des scripts de webhooks pour un agent IA

Utilisez des écouteurs HTTP adossés à des scripts pour transformer des événements externes en messages adressés à une session Octomind en cours, grâce à des
hooks de webhooks personnalisés. Ce guide s’adresse aux utilisateurs qui construisent des intégrations sur mesure et couvre la mise en place, les scripts exécutables, les
métadonnées de requête et le dépannage.

> **`[[hooks]]` et `[[hook]]` : deux systèmes différents.** Ce document traite des **hooks de webhooks HTTP** (`[[hooks]]`, au pluriel, dans
> la configuration principale) : une requête POST externe lance votre script et, sur **sortie 0 avec stdout non vide**, la sortie est
> injectée dans la session. Cela n’a rien à voir avec le `[[hook]]` des garde-fous (au singulier, dans `.agents/guardrails.toml`),
> qui tourne après un résultat d’outil et suit la règle **inverse** : une **sortie non nulle avec stdout non vide** injecte son
> stdout. Pour des hooks de politique après les résultats d’outils, voir [Garde-fous](../usage/18-guardrails.fr.md). Cette page ne traite
> que des écouteurs de webhooks.

## Pour commencer

Les exemples shell ci-dessous supposent un système de type Unix et un Octomind installé et configuré. Créez un script exécutable
minimal dans votre projet :

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

Ajoutez ceci à `hooks.toml` dans le répertoire de configuration d’Octomind. Sous macOS/Linux, le répertoire par défaut est
`~/.local/share/octomind/config` ; sous Windows, `%LOCALAPPDATA%/octomind/config`. Si `OCTOMIND_DATA_DIR` est défini, utilisez
son sous-répertoire `config`. Si `OCTOMIND_CONFIG_PATH` est défini, placez `hooks.toml` à côté de ce fichier de configuration.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

Démarrez depuis le répertoire du projet contenant `hooks/`. Les chemins de scripts relatifs se résolvent depuis le répertoire de travail du
processus Octomind ; utilisez un chemin absolu quand un service démarre ailleurs.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

Depuis un autre terminal, envoyez un événement :

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

Attendez un HTTP `200` avec le corps `ok`. Cela confirme que la sortie du script a été mise en file, pas que l’IA a fini de la traiter. Surveillez la session en cours pour voir la réponse.

## Configurer et activer les hooks

Un hook réunit un écouteur HTTP, un script exécutable et une boîte de réception de session. Chaque requête suit ce trajet :

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

Vous maîtrisez tout ce qui se passe entre la requête HTTP et ce que voit l’IA.

**L’écouteur n’accepte que POST.** Un GET, un PUT ou toute autre méthode renvoie `405 Method Not Allowed` et votre script n’est
jamais lancé. Le script ne peut pas définir le corps de réponse : stdout va dans la boîte de réception de la session. Si votre source d’événements exige une
réponse à un défi, traitez-le dans un adaptateur ou un proxy avant de transmettre les événements à Octomind.

### Champs de configuration

| Champ | Obligatoire/défaut | Signification |
|---|---|---|
| `name` | Obligatoire | Identifiant unique choisi par `--hook` |
| `bind` | Obligatoire | Adresse IP numérique et port, comme `127.0.0.1:9876` ; pas un nom d’hôte |
| `script` | Obligatoire | Chemin d’un fichier exécutable ; invoqué directement, sans analyseur de commandes shell |
| `timeout` | `30` secondes | Limite d’exécution du script ; plage valide `1`–`3600` |

Au chargement, la configuration vérifie que les champs sont non vides, que les noms de hooks et les chaînes `bind` sont uniques, la syntaxe des adresses et la plage des délais pour
tous les hooks configurés. Avant que chaque hook choisi n’écoute, le démarrage vérifie que son script existe et est un fichier ordinaire ; Unix
exige aussi un bit d’exécution. Les hooks non choisis ne subissent pas cette vérification du système de fichiers.

Activez les hooks avec `octomind run --hook NAME` ; répétez `--hook` pour en choisir plusieurs. Seul `run` a cette option et démarre
les écouteurs de webhooks HTTP.

### Garder l’écouteur en vie

Les écouteurs de hooks démarrent pour les sessions `octomind run` interactives comme non interactives et s’arrêtent à la fin de la session. Une
exécution non interactive normale quitte quand il ne reste ni entrées planifiées ni travail en arrière-plan. Utilisez `--daemon` pour la garder
en vie entre les requêtes de webhooks ; après la fin du processus, l’écouteur disparaît et les nouvelles connexions HTTP échouent au lieu
d’atteindre une session. Utilisez `--daemon` pour un agent piloté par hooks sans surveillance.

Quand stdin est un terminal, un démon peut démarrer avec une entrée vide et attendre les hooks en inactivité. Sans **aucun** TTY ni stdin
passé par un pipe, l’exécution échoue au contraire immédiatement avec `No input provided via stdin`. Passez donc un message initial :

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## Observer les événements entrants

En mode `--format jsonl`, chaque message de hook sorti de la file émet un enregistrement `injected` avant le traitement par le modèle. Pour la
requête du démarrage rapide, présentée ici mise en forme pour la lisibilité (le vrai enregistrement JSONL tient sur une ligne) :

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

Plusieurs messages en attente dans la boîte de réception peuvent être traités ensemble dans un seul tour de l’IA. Les consommateurs en aval peuvent reconnaître
`"type":"injected"` avec `"source_kind":"webhook"` pour distinguer les tours déclenchés par un hook des tours utilisateur.

## Écrire un adaptateur d’événements

Ces scripts définissent des formes d’entrée d’exemple, montrées par les commandes POST locales ci-dessous. Adaptez la charge de votre service à ces
formes ; Octomind fournit le corps brut et les métadonnées sans interpréter les événements propres à un service. Enregistrez chaque script dans
le répertoire `hooks/` existant, puis utilisez la configuration à plusieurs hooks ci-dessous pour l’activer.

### Python : adaptateur de suivi de tickets

Enregistrez cet exécutable sous `./hooks/jira.py`.

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js : adaptateur de mentions de chat

Enregistrez cet exécutable sous `./hooks/slack.js`.

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash : adaptateur d’événements de push

Enregistrez cet exécutable sous `./hooks/github-push.sh` pour la configuration à plusieurs hooks ci-dessous.

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby : alerte de supervision personnalisée

Enregistrez cet exécutable sous `./hooks/alerts.rb`.

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go : adaptateur de déploiement compilé

Enregistrez le contenu suivant sous `hooks/deploy.go`. Un code source Go ne peut pas contenir de shebang ; compilez-le et configurez l’exécutable
obtenu comme `script` du hook :

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## Faire tourner plusieurs hooks

Les exemples Python, Node.js, Bash et Ruby exigent leurs interpréteurs respectifs ; l’adaptateur Bash a aussi besoin de `jq`.
Rendez les scripts exécutables avant de démarrer :

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

Ajoutez ces entrées au `hooks.toml` de votre répertoire de configuration. Chaque chemin de script est relatif au répertoire de lancement :

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

Un agent IA, quatre sources d’événements, chacune avec son script dans son langage. Chaque hook écoute sur un port distinct (les
adresses `bind` doivent être uniques). Les événements entrent dans la même conversation, soumise à ses limites habituelles de contexte et de
compression. Les scripts peuvent tourner en parallèle ; ne comptez pas sur l’ordre d’arrivée HTTP pour sérialiser les effets de bord.

### Tester chaque adaptateur

Envoyez un POST à l’adresse d’écoute et cherchez dans le flux JSONL de la session le tour injecté :

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

Utilisez les exemples correspondants pour les trois autres adaptateurs :

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

Pour utiliser l’adaptateur Go compilé, ajoutez sa configuration et activez-le :

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

Un `200` avec le corps `ok` signifie que le script a injecté un message ; un `204` signifie qu’il a quitté avec 0 et un stdout vide (filtré) ;
un `500` signifie que le script a quitté avec un code non nul ou que l’exécution a échoué (voir les journaux d’erreurs). Dans la sortie `--format jsonl` de
l’agent, vous devez voir un enregistrement `injected` dont `source_kind` vaut `webhook`.

## Modèles de conception de scripts

### Filtrer tôt et afficher une demande complète

Quittez avec zéro sans stdout pour ignorer proprement un événement. Envoyez les erreurs de diagnostic sur stderr et réservez stdout au
message que l’IA doit traiter. Pour un script qui n’accepte que les événements de push, placez ceci avant le traitement du corps :

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

Les adaptateurs ci-dessus incluent l’identité de l’événement, les détails utiles et une demande concrète. Afficher un événement de chat
n’envoie pas de réponse à ce service de chat ; configurez les outils nécessaires et demandez explicitement la livraison si vous en avez besoin.

### Valider une signature avant d’afficher

L’écouteur n’authentifie pas lui-même les requêtes. Pour un adaptateur dont le contrat utilise un HMAC SHA-256 dans
`X-Hub-Signature-256`, ce script Python complet échoue quand le secret est absent ou la signature invalide. Il lit
le corps une fois, vérifie exactement ces octets, puis les analyse :

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

Enregistrez-le sous `hooks/signed.py`, rendez-le exécutable et fournissez votre `WEBHOOK_SECRET` partagé au processus Octomind.
`WEBHOOK_SECRET` est défini par ce script, ce n’est pas un champ de configuration d’Octomind. Pour un test local, les deux terminaux peuvent utiliser le
secret de test explicite ci-dessous :

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

Dans le terminal d’envoi :

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### Accorder plus de temps au script

Pour l’adaptateur de déploiement compilé, augmentez le délai de son entrée existante si nécessaire :

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

Remplacez l’entrée `deploy` précédente ; n’ajoutez pas de doublon. Le délai couvre l’écriture du stdin du script et l’attente de sa
sortie, pas la réponse de l’IA ni le téléversement préalable du corps HTTP. À expiration, l’écouteur renvoie `504` et tue le
processus enfant direct ; il ne garantit pas le nettoyage des descendants lancés par le script.

## Questions fréquentes

**Pourquoi le démarrage dit-il `No input provided via stdin` ?** Le démarrage d’un démon sans TTY exige un prompt non vide passé par un pipe. Utilisez la
commande de démarrage complète sous Pour commencer.

**Pourquoi le démarrage a-t-il échoué avant d’écouter ?** Vérifiez que le nom de hook choisi existe, que son script est exécutable, que son
interpréteur est installé et que son adresse numérique d’écoute est libre. Les noms et les chaînes `bind` doivent être uniques dans la configuration.

**Pourquoi l’écouteur s’est-il arrêté ?** Les écouteurs vivent avec la session `run`. Utilisez `--daemon` pour un processus sans surveillance qui doit
attendre entre les requêtes ; un `run --hook` interactif peut aussi attendre à son invite. Une exécution non interactive normale peut quitter
quand ses planifications et son travail en arrière-plan sont épuisés.

**Pourquoi n’y a-t-il pas de réponse de l’IA dans curl ?** La réponse HTTP confirme que le script a été exécuté et sa sortie placée dans la boîte de réception. Lisez la
sortie de la session. Les scripts de hooks ne peuvent choisir ni le corps ni le code de la réponse HTTP.

**Pourquoi un événement a-t-il été ignoré ou rejeté ?** Un stdout vide ou fait seulement d’espaces avec une sortie nulle produit `204`. Une sortie non nulle
produit `500` et journalise stderr. Un JSON invalide est la responsabilité de votre script. Il n’y a pas de déduplication des renvois au
niveau de l’écouteur : implémentez-la dans votre adaptateur si votre expéditeur renvoie des requêtes.

Testez le filtrage et la règle POST uniquement avec le hook du démarrage rapide :

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

Ces commandes renvoient respectivement `204` et `405` tant que cet écouteur tourne.

## Référence de l’écouteur

**Codes d’état HTTP renvoyés à l’appelant :**

| Situation | État | Injecté ? |
|---|---|---|
| Méthode autre que POST | `405 Method Not Allowed` | non — script non lancé |
| Corps illisible | `400 Bad Request` | non |
| Script sorti avec 0, stdout non vide | `200 OK` (corps `ok`) | oui |
| Script sorti avec 0, stdout vide ou fait d’espaces | `204 No Content` | non — ignoré |
| Sortie non nulle / échec de lancement / erreur d’E/S de sortie | `500 Internal Server Error` | non ; les sorties non nulles journalisent stderr, les autres échecs journalisent leur erreur |
| Script plus long que `timeout` | `504 Gateway Timeout` | non |

### Environnement de la requête

Le script hérite de l’environnement du processus Octomind, plus ces variables propres à la requête :

| Variable | Exemple | Description |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | Quel hook s’est déclenché |
| `HOOK_METHOD` | `POST` | Méthode HTTP |
| `HOOK_PATH` | `/webhook/jira` | Chemin de la requête |
| `HOOK_QUERY` | `token=abc` | Chaîne de requête |
| `HOOK_CONTENT_TYPE` | `application/json` | En-tête Content-Type |
| `HOOK_SESSION` | `my-agent` | Nom de la session |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | Tout en-tête sous `HOOK_HEADER_*` |

Utilisez-les pour router différents types d’événements dans un seul script, valider des signatures ou filtrer par source.

Les noms d’en-têtes sont mis en majuscules et les traits d’union deviennent des tirets bas : `X-Issue-Event` devient `HOOK_HEADER_X_ISSUE_EVENT`. Seules
les valeurs d’en-têtes représentables en texte sont exportées. Tout chemin POST est accepté ; utilisez `HOOK_PATH` et `HOOK_QUERY` dans votre
script si vous avez besoin de routage. `0.0.0.0` écoute sur toutes les interfaces IPv4 ; les exemples écoutent en loopback pour des appelants locaux.

Implémentation : [écouteur HTTP et exécution du script](../../src/session/webhook_listener.rs), [validation
de la configuration](../../src/config/validation.rs) et [cycle de vie de session CLI](../../src/session/chat/session/main_loop.rs).

## Voir aussi

- [Démon et hooks](../integration/03-daemon-and-hooks.fr.md)
- [Agent piloté par événements](02-event-driven-agent.fr.md)
- [Garde-fous](../usage/18-guardrails.fr.md)
- [Variables d’environnement](../reference/04-environment-variables.fr.md)
