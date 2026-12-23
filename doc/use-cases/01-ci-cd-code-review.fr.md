# Revue de code IA automatisée dans les pipelines CI/CD

Ajoutez des revues Octomind à un pipeline CI avec des prompts sur stdin, des résultats structurés et une barrière shell pour les pull requests.

## Pour commencer

Installez Octomind avec le [guide d’installation](../usage/01-installation.fr.md) et rendez `git` et `jq` disponibles sur votre
runner CI. Authentifiez-vous en local, puis stockez la clé `OCTOHUB_API_KEY` émise dans votre gestionnaire de secrets CI :

```bash
octomind login
```

La sortie de la connexion montre le fichier qui contient la clé. Le modèle principal livré est `octohub:auto` ; injectez le secret sous
`OCTOHUB_API_KEY` dans l’environnement du runner. `run` ne prend en argument positionnel qu’un rôle ou un tag de tap ; le prompt
vient de stdin.

## Choisir le format de sortie

Deux faits déterminent tout ce qui suit, posez-les dès le départ :

1. **`--format plain` est une sortie destinée à l’humain, pas des données.** La réponse de l’assistant est encadrée de règles horizontales `─────`
   et rendue en markdown par défaut ; le style terminal s’applique quand l’environnement de sortie le prend en charge. Ce n’est pas une
   entrée pour `jq`.
2. **`--format jsonl` est la surface lisible par machine.** Elle émet un *flux* d’objets JSON étiquetés par type, un par ligne :
   `assistant`, `cost` et (quand ils surviennent) `thinking`, `tool_use`, `tool_result`, `status`. Ce n’est PAS un objet JSON
   unique. Pour obtenir la réponse du modèle, filtrez la ou les lignes `assistant` du flux.

> **Sortie structurée :** `octomind run --schema <PATH>` charge un JSON Schema et exige que le modèle résolu gère la
> sortie contrainte par schéma. `--format jsonl` contrôle toujours le transport : la réponse du modèle apparaît dans les événements `assistant`
> du flux JSONL. L’application stricte du schéma est demandée au fournisseur.

> **À propos des agents :** les commandes ci-dessous utilisent l’agent de tap `developer`. Il est livré par le tap intégré par défaut
> `muvon/tap`, cloné automatiquement à la première utilisation et mis à jour aux résolutions suivantes. Voir [Système de
> taps](../integration/04-tap-system.fr.md).

### De base : relire depuis stdin

Extrayez la tête de la pull request et récupérez la branche cible. Les exemples utilisent `origin/main`. Remplacez par votre ref
cible si elle diffère. Dans un checkout superficiel, récupérez assez d’historique pour que Git trouve l’ancêtre commun. Les trois points
de `git diff origin/main...HEAD` comparent cet ancêtre à `HEAD`, les changements faits seulement sur la branche cible restent donc
hors de la revue.

En mode non interactif, Octomind lit le message **entier** depuis stdin, un flux unique. Ne combinez pas un pipe avec une
here-string (`<<<`) ; un seul atteint stdin et l’autre est perdu en silence. Construisez le prompt complet, diff
compris, et passez-le en une fois :

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

La sortie `--format plain` est encadrée et peut être stylée pour le terminal, ce qui convient à un humain qui lit le journal. Utilisez le JSONL
pour extraire la réponse par programme.

## Configurer une revue structurée

Créez un fichier de schéma, passez-le avec `--schema`, lancez avec `--format jsonl`, puis extrayez du flux la dernière charge `assistant` :

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

Enregistrez ceci sous `review-schema.json` à la racine du dépôt. Enregistrez le script suivant sous `ci-review.sh` :

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## Lancer la barrière CI

Lancez le script depuis la racine du dépôt. Configurez votre job CI pour qu’il échoue si le script quitte avec un code non nul.

```bash
bash ci-review.sh
```

Le script quitte avec 1 en cas de changement demandé ou de problème de gravité `error`. `set -euo pipefail` fait aussi échouer le job sur les échecs
de commande, de fournisseur et d’analyse JSON. Une revue `--format plain` lisible par un humain ne bloque pas à elle seule sur les
constats.

Pour une revue à plusieurs étapes, voir [workflows de développement personnalisés](03-custom-development-workflow.fr.md).

## Des journaux CI propres

Pour garder la sortie CI nette :

- Le mode non interactif (`--format plain`/`jsonl` avec stdin en pipe) n’affiche ni indicateur d’activité ni animations ; ceux-ci n’apparaissent que dans
  un terminal interactif.
- Mettez `log_level = "none"` dans la configuration (ou `octomind config --log-level none`) pour supprimer la journalisation informative.
- Restreignez les écritures du système de fichiers avec l’option `--sandbox` (ou `sandbox = true` dans la configuration). La politique du système autorise
  l’arbre de travail et les chemins d’état et temporaires propres à la plateforme décrits par l’implémentation du bac à sable. Octomind peut utiliser
  les outils de fichiers et de shell configurés, pas seulement le diff que vous passez en pipe.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

Le bac à sable restreint les écritures sur les systèmes Linux/macOS pris en charge ; il autorise les chemins d’état en plus du checkout. Il ne
met pas le checkout en lecture seule. Les plateformes non prises en charge avertissent et continuent sans restriction d’écriture ; Linux peut aussi
continuer sans application quand Landlock est indisponible.

## Questions fréquentes

- **Pourquoi stdin semble-t-il vide ?** Passez un prompt non vide. Un diff peut être vide, incluez donc l’instruction même quand aucun
  fichier n’a changé. `--format` avec un stdin de terminal échoue, sauf en mode démon.
- **Pourquoi `jq` échoue-t-il ?** Analysez le JSONL comme un flux, prenez la dernière réponse `assistant`, puis analysez son `content`.
  Ne concaténez pas des réponses d’assistant distinctes et ne donnez pas la sortie plain encadrée à `jq`.
- **Pourquoi la demande avec schéma échoue-t-elle ?** Le modèle résolu doit gérer la sortie structurée, et le fournisseur doit accepter
  votre schéma. `--schema` lit un objet JSON dans un fichier ; il ne transforme pas le transport plain en JSONL.

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
- [Workflows de développement personnalisés](03-custom-development-workflow.fr.md)
