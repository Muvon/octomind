# Garde-fous : politiques, hooks et validateurs pour des agents d’IA sûrs

Avec `.agents/guardrails.toml`, posez des garde-fous à un agent d’IA : transformez la saisie, refusez des appels d’outils, lancez des scripts de retour. Ce guide
s’adresse aux auteurs de projets qui configurent ces règles et vérifient leurs limites d’exécution.

Pour des contrôles sémantiques par rapport à la demande de l’utilisateur, le plugin Besydr a un contrôle d’admission des outils (activé par
défaut). Il s’exécute avant les outils ; voir [Plugin Besydr](14-supervisor.fr.md) et
[la mécanique de Besydr](https://besydr.com/docs/mechanics).

## Pour commencer

Depuis la racine du projet, créez un script de transformation de saisie :

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

Ajoutez cette entrée à `.agents/guardrails.toml` (créez le fichier s’il n’existe pas) :

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

Démarrez une nouvelle session pour le charger :

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

Le pipe ajoute la règle au début de la saisie. Les exemples ci-dessous sont des variantes ou des ajouts à ce fichier ; ne combinez pas
plusieurs pipes attrape-tout, car un message ne peut correspondre qu’à un seul. Les exemples de scripts supposent Unix et l’interpréteur nommé
installé ; rendez chaque fichier exécutable après l’avoir enregistré. `command` et `script` sont des chemins d’exécutables, pas des
chaînes de commande shell avec arguments.

## Vue d’ensemble

| Section | Phase | Ce qu’elle fait | Effet |
|---|---|---|---|
| `[[pipe]]` | Avant le modèle | Transformer ou valider la saisie de l’utilisateur avant que le modèle la voie | Sortie non nulle → arrêt net ; stdout remplace le message utilisateur |
| `[[guard]]` | Avant l’appel | Empêcher un outil de tourner | Résultat d’erreur synthétique renvoyé au modèle |
| `[[hook]]` | Après le résultat | Lancer un script sur le résultat de l’outil | Sortie non nulle → stdout du script mis dans la boîte de réception de la session (livré comme retour géré par le système à une requête ultérieure) |
| `[[validator]]` | Fin de tour | Lancer un script après le message final de l’assistant | Sortie non nulle → stdout enveloppé dans `<validation>` mis dans la boîte de réception |

Les quatre vivent dans le même fichier. Rien n’est obligatoire ; fichier absent = aucune règle rédigée. Un plugin peut enregistrer d’autres
règles pour une session ; Octomind les ajoute après les vôtres (voir [Questions fréquentes](#questions-fréquentes)).

**Qui peut arrêter et qui ne fait que suggérer :** seuls `[[pipe]]` et `[[guard]]` peuvent *bloquer* : un pipe arrête le message avant que
le modèle le voie, un garde arrête un appel d’outil avant qu’il tourne. `[[hook]]` et `[[validator]]` ne peuvent que *suggérer* : leur
retour n’annule pas le résultat de l’outil ; ils mettent un message dans la boîte de réception que le modèle lit au tour suivant.

## Emplacement du fichier

`<workdir>/.agents/guardrails.toml` : relu au début de chaque session. Les erreurs d’analyse sont affichées sur stderr et traitées comme
l’absence de règles ; un fichier cassé ne fait jamais planter une session interactive. Une exécution à laquelle personne ne peut répondre (saisie par pipe ou
`--format`, avec ou sans `--daemon`) refuse au contraire de démarrer, avec l’erreur d’analyse et un code de sortie non nul, elle ne tourne donc jamais
sans les règles qu’elle devait appliquer.

Les règles et l’historique d’exécution sont propres à la session. Les modifications ne sont pas rechargées à chaud. Démarrez une nouvelle session pour recharger les règles et remettre
l’historique à zéro.

Les scripts qu’une règle lance sont figés en même temps que les règles : leur contenu est lu au chargement, et chaque
exécution lance ce contenu depuis une copie privée dans le répertoire de données d’Octomind (`<data>/guardrails/`), pas le fichier du
workdir. Modifier un script de pipe, de hook ou de validateur en pleine session garde donc la règle inchangée ; la modification
s’applique au rechargement suivant. Cela empêche aussi l’agent de changer ou de désactiver une règle en réécrivant son script. Un
script absent au chargement des règles n’est pas pris en compte s’il apparaît plus tard dans la session.

Comme `$0` pointe vers la copie privée, un script qui charge des fichiers voisins doit utiliser `$OCTOMIND_SCRIPT_DIR`
(le répertoire du script d’origine) au lieu de `dirname "$0"`. Les chemins relatifs au workdir continuent de marcher : `cwd` reste
le workdir de la session.

## Langage de correspondance

Utilisé dans `match` (gardes, hooks) et dans les entrées `when` (gardes, validateurs) :

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = le nom exact de capacité MCP résolu depuis les manifestes de taps ou la surcouche d’exécution (par exemple `shell`,
  `filesystem-read`, `filesystem-write`). La correspondance est une égalité, pas un préfixe ni une comparaison floue : un nom d’outil ou de serveur
  MCP ne marche que s’il est aussi le nom exact de la capacité résolue. Les outils sans capacité propriétaire ne correspondent jamais.
- **regex sur tout le JSON des arguments** = l’objet params de l’appel sérialisé en JSON puis comparé. Pour des motifs sur n’importe quel argument.
- **ciblée sur un argument** = regex comparée à la seule valeur de cet argument. Les chaînes sont comparées directement (sans guillemets) ;
  les tableaux, objets et nombres sous leur forme JSON. Exemple : `paths=secret` correspond à `paths=["a","b/secret.env"]`
  car la chaîne examinée devient `["a","b/secret.env"]`.

> **Deux espaces de noms, un mot.** Le mot « capability » apparaît à trois endroits avec **deux sens différents**, attention donc :
> - dans les cibles de `match` / `when` et dans la charge du hook (champ `capability` / variable `OCTOMIND_CAPABILITY`), c’est un
> **nom de capacité** : la capacité de tap résolue qui possède l’outil (par exemple `shell`, `filesystem-read`).
> - dans `[[guard]] has`, c’est un **nom de serveur MCP** : le nom d’une entrée `[[mcp.servers]]` configurée et active pour le
> rôle (par exemple `core`, `runtime`, `orchestration`, `filesystem`). Ce ne sont *pas* des noms de capacités, `has = "filesystem-read"`
> ne marche donc que si c’est aussi un nom de serveur configuré.

### Comment un appel d’outil se résout en capacité

Les cibles de `match` / `when` et la valeur `capability`/`OCTOMIND_CAPABILITY` des hooks utilisent toutes un **nom de capacité**. Octomind
résout le couple `(server, tool)` d’un appel en ce nom ainsi :

1. **Les manifestes statiques de taps d’abord** : une carte `(server, tool) → capability` est construite d’après les `allowed_tools` de chaque
  capacité installée. Une capacité « possède » un outil quand ses `allowed_tools` listent `server:tool` (exact) ou `server:*`
  (joker). Les entrées exactes `(server, tool)` priment sur `server:*` ; le premier propriétaire découvert gagne dans
  chaque carte.
2. **Repli sur la surcouche d’exécution** : les outils supplémentaires de serveurs statiques apportés par une activation de capacité à l’exécution sont vérifiés
  ensuite, avec des noms d’outils exacts.
3. **Pas de propriétaire → pas de correspondance.** Un outil sans entrée dans ces deux recherches ne se résout en aucune capacité et ne peut pas correspondre à une cible.
  Des outils configurés directement peuvent tout de même avoir un propriétaire si une capacité installée déclare leur couple `(server, tool)`.

Le nom de capacité de l’outil `view`, par exemple, est donc la capacité de tap qui liste `filesystem:view` (ou `filesystem:*`)
dans ses `allowed_tools`, pas le nom de serveur `filesystem`. `/mcp full` montre les noms de serveurs et d’outils, pas la carte de
propriété des capacités. Examinez les fichiers de fournisseurs des capacités installées et, pour une observation en direct, la valeur `capability` de la charge
d’un hook. Le hook ci-dessous marche sans filtre `match`, y compris pour les outils locaux sans capacité
propriétaire :

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

Activez `/loglevel debug` et faites un appel d’outil. Ce script de diagnostic sort avec 1 pour que le lanceur de hooks journalise stderr ; son
stdout vide évite tout retour dans la boîte de réception. Retirez le hook de diagnostic quand vous avez fini.

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## Conditions `when` (liste signée)

Utilisées par `[[guard]]` (historique de toute la session) et `[[validator]]` (historique depuis la dernière exécution). Chaque entrée est une cible
précédée d’un signe :

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = au moins un appel correspondant existe dans la fenêtre d’historique pertinente.
- `-target` = aucun appel correspondant n’existe dans cette fenêtre.

Toutes les entrées `when` sont combinées par ET. L’historique est le journal des appels autorisés de la session, notés avant exécution ; les appels bloqués
n’y entrent pas, et une erreur ultérieure d’un outil n’efface pas un appel autorisé.

## Garde-fou `pipe` : transformation de la saisie avant le modèle

Lance un script correspondant sur la saisie brute de l’utilisateur **avant que le modèle la voie**. Le script reçoit le message sur
stdin ; son stdout remplace le message envoyé au modèle. Une sortie non nulle est un arrêt net : le message n’est pas envoyé au
modèle et une erreur est affichée.

Au plus un `[[pipe]]` peut correspondre par message ; plusieurs correspondances sont une erreur.

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### Fonctionnement

- Évalué à chaque message de l’utilisateur (sous réserve des filtres).
- Ordre d’évaluation des filtres (du moins coûteux au plus coûteux) : `roles` → `when` → `match`.
- Au plus un pipe par message. Si deux pipes ou plus correspondent, une erreur est affichée et le message n’est pas envoyé
  au modèle.
- Le pipe tourne dans le répertoire de travail de la session.
- Délai d’attente de la sortie : 300 secondes (comme les hooks et validateurs) ; stdin est écrit en parallèle.

### Champs

| Champ | Type | Obligatoire | Notes |
|---|---|---|---|
| `name` | chaîne | oui | identifiant, utilisé dans les messages d’erreur et la variable `PIPE_NAME` |
| `command` | chemin | oui | chemin du script, relatif au workdir (ou absolu) |
| `match` | regex | non | regex sur le texte du message ; vide = tous les messages |
| `when` | énumération | non | `"first"` (premier message seulement) ou `"any"` (défaut, chaque message) |
| `roles` | liste de chaînes | non | filtre de rôle ; une entrée correspond exactement au tag de l’agent en cours, ou nomme son espace de noms (la partie avant `:`). `developer` correspond à `developer` et `developer:acme` ; `developer:acme` seulement à cette variante ; `developer:default` est `developer` |

### Contrat du script

| Canal | Usage |
|---|---|
| **cwd** | workdir de la session |
| **stdin** | texte brut du message utilisateur |
| **env** | `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR`, `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` |
| **stdout** | remplace le message utilisateur (tel quel, sans retrait d’espaces) |
| **stderr** | journalisé en débogage ; utilisé dans l’erreur de rejet sur sortie non nulle |
| **exit 0** | stdout devient le nouveau message utilisateur |
| **exit ≠ 0** | arrêt net : erreur affichée, message non envoyé au modèle |
| **délai** | 300 s ; tué → arrêt net |

### Variables d’environnement

| Variable | Description |
|---|---|
| `OCTOMIND_ROLE` | rôle de la session courante (par exemple `developer`) |
| `OCTOMIND_WORKDIR` | chemin du répertoire de travail de la session |
| `OCTOMIND_SCRIPT_DIR` | répertoire du script d’origine (`$0` est la copie instantanée de la session) |
| `PIPE_NAME` | le champ `name` de l’entrée `[[pipe]]` |
| `PIPE_RUN_COUNT` | nombre d’appels de ce pipe dans la session (commence à `1`) |
| `SESSION_MESSAGE_COUNT` | nombre d’entrées passées par la voie de traitement des pipes, tentative courante comprise même si aucun pipe ne correspond ou si elle est rejetée ; ce n’est pas un compte des commandes slash |

### Exemple : valider le format de la saisie

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

Enregistrez ceci dans `scripts/validate-input.sh` et lancez `chmod +x scripts/validate-input.sh` :

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

Avec ce pipe à la place de celui du démarrage rapide, essayez :

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

Les commandes slash connues sont traitées à part ; un pipe n’est pas un moyen d’interdire `/exit` ou `/done`.

### Exemple : enrichir le premier message avec du contexte

Réutilisez le script du démarrage rapide avec ce pipe à la place de l’entrée attrape-tout :

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` : règles de refus avant appel

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### Fonctionnement

- Évaluées dans l’ordre de déclaration ; **la première correspondance gagne**.
- Toutes les conditions sont combinées par ET. La règle ne se déclenche que si :
  - la cible `match` correspond à l’appel courant, ET
  - chaque entrée de `has` est le nom d’un **serveur** MCP de la configuration fusionnée du rôle, ET
  - chaque élément de `when` est satisfait par le journal d’appels de la session.
- **`has` utilise des noms de serveurs MCP, pas de capacités.** Il est vérifié contre l’ensemble des entrées `[[mcp.servers]]`
  configurées et actives pour le rôle courant (par exemple `core`, `runtime`, `orchestration`, `filesystem`), *pas* contre le vocabulaire de capacités
  de `match`/`when`. Le contrôle lit les noms de serveurs de la configuration fusionnée ; il ne vérifie pas de connexion vivante et n’inclut
  pas tous les serveurs enregistrés dynamiquement.
- Quand la règle se déclenche, l’appel est **bloqué** avant l’exécution. Le modèle reçoit une erreur d’outil synthétique :
  `[guardrail] <message>`.

### Champs

| Champ | Type | Obligatoire | Notes |
|---|---|---|---|
| `match` | cible | oui | l’appel à repérer |
| `has` | chaîne ou liste | non | filtre sur les noms de **serveurs** MCP configurés (par exemple `core`, `filesystem`) ; vide = pas de filtre. Pas un nom de capacité. |
| `when` | liste de `+/-target` | non | filtre d’historique ; vide = pas de filtre |
| `message` | chaîne | oui | le texte que voit le modèle |

### Exemple : politique de shell par paliers

Ces exemples exigent des noms de capacités installées `shell` et `filesystem-read`, et un serveur configuré nommé
`filesystem` là où `has` est utilisé. Ils comparent le texte littéral des arguments, pas la sémantique du shell ; ils ne couvrent pas toutes les
commandes destructrices équivalentes.

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` vérifie que le serveur MCP `filesystem` est dans la configuration fusionnée du rôle ; `when = ["-filesystem-read"]`
vérifie que la *capacité* `filesystem-read` n’a pas encore été utilisée dans cette session : deux espaces de noms différents qui travaillent
ensemble.

### Performances

Les gardes sont évalués **par lot, dans l’ordre d’arrivée, avant tout lancement d’outil**. Chaque appel autorisé est noté dans le journal de
session pour que l’appel suivant du même lot le voie par `when`, même avant que le précédent ait été exécuté ou réussi.
Les appels bloqués n’atteignent jamais l’exécuteur : aucun temps perdu.

---

## `[[hook]]` : scripts après résultat

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### Fonctionnement

- Se déclenche à l’arrivée de chaque résultat d’outil, après la fin du lot ordinaire et avant la troncature ou condensation et la
  livraison au modèle.
- Tous les hooks correspondants se déclenchent (pas de « premier gagne »). Plusieurs hooks se composent.
- Sautés pour les outils bloqués par un garde-fou : leur résultat synthétique n’est pas un vrai résultat.
- Le script reçoit le contexte de l’outil sur stdin et dans l’environnement. Exit 0 = rien ; exit ≠ 0 = stdout mis dans la boîte de réception
  de la session (livré comme retour géré par le système à une requête ultérieure). Stdout est d’abord nettoyé de ses espaces ; s’il est vide
  ensuite, rien n’est mis, même sur sortie non nulle.

### Champs

| Champ | Type | Obligatoire | Notes |
|---|---|---|---|
| `match` | cible | non | filtre d’appel ; vide ou blanc = tout outil (sauté, traité comme pas de filtre) |
| `result` | regex | non | regex sur le texte du résultat ; `result = ""` compile en une regex qui correspond à tout (contrairement à `match`, qui saute le vide), elle correspond donc à tout résultat, vide compris |
| `on` | énumération | non | `success`, `error` ou `any` (défaut) |
| `script` | chemin | oui | relatif au workdir ou absolu |

### Contrat du script

| Canal | Usage |
|---|---|
| **cwd** | workdir de la session |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}` (`capability` = nom de capacité résolu, ou `null` si l’outil n’appartient à aucune capacité) |
| **env** | `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS=1\|0`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | mis dans la boîte de réception si exit ≠ 0 ; nettoyé d’abord |
| **stderr** | journalisé en débogage pour les sorties non nulles, jamais injecté ; le stderr d’un exit 0 n’est pas journalisé |
| **exit 0** | rien |
| **exit ≠ 0** | stdout nettoyé → boîte de réception ; s’il est vide après nettoyage, rien n’est mis |
| **délai** | 300 s ; tué → aucune injection |

### Exemple : analyser les erreurs cargo après chaque build

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

Enregistrez ceci dans `.agents/hooks/cargo-summary.sh` (exige `jq`) et rendez-le exécutable :

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

Cet appel direct doit afficher le message de diagnostic et sortir avec 1 ; il ne lance pas Cargo.

---

## `[[validator]]` : scripts de fin de tour

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### Fonctionnement

- Se déclenche une fois à la fin du tour de l’assistant (après le message final du modèle sans autre appel d’outil).
- Un curseur par validateur dans le journal d’appels de la session. `when` est évalué sur `call_log[cursor..]`, soit les **appels depuis
  la dernière exécution de ce validateur**. À l’exécution, le curseur avance à `call_log.len()`.
- Tous les filtres sont combinés par ET. Aucun défini → se déclenche à chaque tour (comme une compétence).
- Les validateurs de garde-fous tournent à la fin de **chaque** tour de l’assistant (sous réserve des seuls filtres `roles`/`when`/`match`).
  Ils forment un système distinct des scripts validate des compétences (`SKILL.md`) et ne sont **pas** contrôlés par le drapeau de configuration
  `[skills].auto_validation`, qui ne régit que les validateurs de compétences.
- Sur exit ≠ 0, stdout est nettoyé, puis enveloppé en `<validation validator="<name>">…</validation>` et mis dans la
  boîte de réception. S’il est vide après nettoyage, rien n’est mis, même sur sortie non nulle.

### Champs

| Champ | Type | Obligatoire | Notes |
|---|---|---|---|
| `name` | chaîne | oui | identifiant unique, utilisé pour le curseur et la balise XML |
| `match` | regex | non | comparé au texte du message final de l’assistant |
| `when` | liste de `+/-target` | non | contrôle d’historique sur la tranche depuis la dernière exécution |
| `roles` | liste de chaînes | non | filtre de rôle ; une entrée correspond exactement au tag de l’agent en cours, ou nomme son espace de noms (la partie avant `:`). `developer` correspond à `developer` et `developer:acme` ; `developer:acme` seulement à cette variante ; `developer:default` est `developer` |
| `script` | chemin | oui | relatif au workdir ou absolu |

### Ordre de court-circuit des filtres (du moins coûteux au plus coûteux)

1. **filtre de rôle** : sauter entièrement le validateur si aucune entrée de la liste ne correspond au rôle de la session courante.
2. **filtre `when`** : découper le journal d’appels depuis le curseur de ce validateur et lancer les contrôles `+used / -unused`.
3. **regex `match`** : passer la regex sur le texte du message final de l’assistant.

Seuls les validateurs qui passent les trois filtres lancent leur script. Le curseur avance **quand la tâche d’exécution asynchrone est
planifiée**, avant de savoir si le lancement du processus a réussi. Un échec de lancement, un délai dépassé ou une sortie non nulle consomment tout de même
cette fenêtre d’historique.

### Contrat du script

| Canal | Usage |
|---|---|
| **cwd** | workdir de la session |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`, `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | nettoyé, puis enveloppé et mis dans la boîte de réception si exit ≠ 0 |
| **stderr** | journalisé en débogage pour les sorties non nulles ; le stderr d’un exit 0 n’est pas journalisé |
| **exit 0** | rien |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → boîte de réception ; si stdout est vide après nettoyage, rien n’est mis |
| **délai** | 300 s |

`triggered_by` liste les appels de la tranche depuis la dernière exécution qui correspondent à une cible `+used`. Quand le validateur n’a aucune
cible `+used`, il contient à la place **chaque** appel de la tranche, soit tout ce qui s’est passé depuis sa dernière
exécution, un validateur permanent voit donc toute la fenêtre d’activité.

### Exemple : rappeler de vérifier après des modifications

L’historique ne prouve pas que les tests ont réussi : la condition shell négative ci-dessous signifie qu’aucun appel correspondant n’a été tenté, pas
qu’aucune exécution n’a réussi. Le script demande au modèle de respecter les consignes de vérification de l’utilisateur.

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

Enregistrez ceci dans `.agents/validators/remind-tests.sh` et rendez-le exécutable :
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### Exemple : contrôle permanent de la réponse

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

Sans filtres, il tourne à chaque fin de tour par la voie de réponse partagée. Enregistrez ce script complet dans
`.agents/validators/validation-statement` :

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

Ce contrôle direct émet un retour et sort avec 1 ; incluez une déclaration de validation pour obtenir exit 0. Les validateurs de garde-fous n’ont
pas de plafond `[skills].max_retries`, concevez donc des scripts qui cessent d’émettre un retour une fois le problème traité.

---

## Fonctionnement de l’historique (journal d’appels)

Pour les lots d’outils ordinaires, la session tient un unique journal ordonné : `Vec<(capability, params)>`. Chaque
appel d’outil **autorisé** y est ajouté avant exécution, un appel reste donc dans l’historique même si l’outil externe renvoie ensuite
une erreur. Les appels bloqués ne sont pas notés car ils ne s’exécutent jamais.

- Le `when` de `[[guard]]` lit tout le journal (historique de la session).
- Le `when` de `[[validator]]` lit `log[cursor..]`, le curseur étant propre à chaque validateur.
- `[[hook]]` n’utilise pas `when` : c’est une réaction par résultat.

Ces conditions suivent les appels tentés, pas leurs résultats. Une condition `+shell(command=cargo test)` peut être satisfaite par un
test en échec ou un appel autorisé plus tôt dans le même lot. Utilisez de vrais contrôles par script ou les résultats d’outils pour établir
la réussite.

L’action `capability` de `tap` en appel unique dans la session principale s’exécute en ligne. Les règles `[[guard]]` s’y appliquent et elle entre dans le
journal des appels, mais les scripts `[[hook]]` ne s’exécutent pas pour elle. Les garde-fous ne sont pas un bac à sable complet pour les processus ni le système de fichiers.

---

## Ordre d’exécution

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## Routage vers la boîte de réception

Les injections des hooks et validateurs arrivent dans la **boîte de réception de la session**, la même file que les validateurs de compétences, les messages
planifiés, les webhooks, etc. La boucle de session vide la boîte avant la requête d’API suivante. Chaque script à sortie non nulle avec un
stdout nettoyé non vide produit une entrée ; les entrées sont vidées dans leur ordre d’arrivée.

Types de sources de la boîte de réception (le champ `source_kind` de la sortie JSONL/WebSocket) émis par les garde-fous :

| Source | Quand |
|---|---|
| `guardrail_hook` | un script `[[hook]]` est sorti avec un code non nul (avec un stdout nettoyé non vide) |
| `guardrail_validator` | un script `[[validator]]` est sorti avec un code non nul (avec un stdout nettoyé non vide) |

Ces deux valeurs permettent de distinguer les injections des garde-fous des autres sources de la même file :
`skill_validator`, `schedule`, `monitor`, `background_job`, `webhook`, `tap_run`, `skill` et `inject`. Filtrez le flux JSONL/WebSocket
par `source_kind` pour ne garder que la sortie des garde-fous. Voir [Serveur
WebSocket](../integration/01-websocket-server.fr.md) pour le schéma complet de sortie structurée.

---

## Conseils de rédaction

- **Commencez permissif, resserrez avec le temps.** Un mauvais `[[guard]]` bloque du vrai travail ; un mauvais `[[validator]]` ne fait qu’insister.
  Préférez les validateurs pendant la mise au point.
- **Utilisez `+used / -unused` pour les règles conditionnelles, pas des `[[guard]]` séparés.** Composer deux règles avec `when` est plus clair
  que trois règles sans historique.
- **Gardez les scripts rapides.** Les scripts de hooks et de validateurs tournent de façon synchrone à la limite du tour ; un script de 30 secondes est une
  pause de 30 secondes. Le délai de 300 s est un filet de sécurité, pas un objectif.
- **stdout = le message, stderr = le débogage.** Si vous injectez du bruit, il consomme le contexte du modèle et peut déclencher
  une autre réponse. Le retour est géré par le système, ce n’est pas une nouvelle instruction de l’utilisateur. Soyez précis.
- **Vérifiez d’abord le comportement des scripts.** Utilisez les exemples directs par stdin ci-dessus, puis observez les injections réelles en session. Par
  exemple, avec le validateur validation-statement installé :

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

Cela vérifie les événements de retour, pas si un garde a refusé un outil. Les gardes renvoient des erreurs d’outil plutôt que des événements injectés de
hook ou de validateur, et le choix d’outils du modèle peut varier.

---

## Différences avec les compétences

| | Validateurs de compétences (`programming-rust`, etc.) | Garde-fous (`[[validator]]`) |
|---|---|---|
| Source | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml` (projet) |
| Déclencheur | compétence active et validation activée | déclaré dans le fichier de garde-fous |
| État | activation automatique de la compétence | curseur par validateur dans le journal d’appels |
| Filtre | toujours quand la compétence est active | `roles` + `when` + `match` |
| Contrôlé par `[skills].auto_validation` | oui : le drapeau active ou désactive les scripts validate des compétences | non : les validateurs de garde-fous tournent toujours en fin de tour |
| Enveloppe | `<validation skill="…">` | `<validation validator="…">` |

Ils partagent la voie de la boîte de réception et le principe d’activation par échec, mais vivent à des niveaux différents : les compétences sont réutilisables
d’un projet à l’autre, les garde-fous sont une politique propre au projet.

## Questions fréquentes

**Pourquoi la règle ne s’est-elle pas chargée ?** En session interactive, une erreur d’analyse désactive tout le fichier rédigé
(les exécutions non interactives refusent au contraire de démarrer). Vérifiez la syntaxe TOML, l’échappement des regex, les entrées `when` signées et l’unicité
des noms de pipes et de validateurs. Démarrez une nouvelle session et examinez la sortie de débogage :

```bash
octomind config --log-level debug
octomind run developer
```

**Pourquoi une règle de refus ne correspond-elle pas ?** Sa cible est un nom de capacité résolu, pas un nom d’outil. Utilisez le hook de propriété
ci-dessus ; les outils sans propriétaire exigent un hook sans filtre ou un autre mécanisme. `has` vérifie la présence d’un serveur dans la
configuration, et un filtre `roles` correspond au tag de l’agent ou à son espace de noms.

**Pourquoi le retour d’un script est-il absent ?** Les hooks et validateurs n’injectent qu’un stdout non vide sur sortie non nulle. Un délai dépassé ou un échec de
lancement n’injecte aucun retour de réparation. Vérifiez les permissions d’exécution et le chemin du script. L’enfant direct est tué au
délai dépassé ; le nettoyage des processus descendants n’est pas garanti.

**Les règles générées écrasent-elles ce fichier ?** Non. Un plugin peut enregistrer des règles pour une session, et Octomind les ajoute
après les vôtres. Le plugin Besydr le fait pour ses règles générées, activées par défaut ; gérez-les
avec sa commande `/learning evolution`. Voir [Apprentissage](13-learning.fr.md).

## Références du code source

| Surface | Source |
|---------|--------|
| Schéma du fichier et correspondance | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| État de session, propriété, historique | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| Exécution des pipes | [src/session/pipe.rs](../../src/session/pipe.rs) |
| Hooks et validateurs | [src/session/hooks.rs](../../src/session/hooks.rs) |
| Ordre des lots et routage vers la boîte de réception | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs), [src/session/inbox.rs](../../src/session/inbox.rs) |
| Règles enregistrées par des plugins | [src/session/guardrails.rs](../../src/session/guardrails.rs) (`sync_plugin_rules`) |

## Voir aussi

- [Compétences](15-skills.fr.md)
- [Outils locaux](17-local-tools.fr.md)
- [Efficacité en tokens](16-token-efficiency.fr.md)
- [Apprentissage entre sessions](13-learning.fr.md)
- [Serveur WebSocket](../integration/01-websocket-server.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
