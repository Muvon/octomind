# Outils locaux : transformer les scripts du projet en outils MCP

Utilisez les outils locaux pour exposer des scripts du projet comme actions MCP sans ajouter de configuration de serveur MCP. Ce guide traite
des en-têtes de scripts, des entrées et des sorties, ainsi que de la découverte et de la gestion des échecs.

## Démarrage rapide

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

Dans la session, le modèle voit désormais `echo` sous le serveur `local`. Lancez `/mcp list` (ou `/mcp full` pour les schémas
des paramètres) pour confirmer sa découverte :

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

Les arguments de l’outil `echo` sont :

```json
{"message":"hello","uppercase":true}
```

Son résultat en cas de succès est `HELLO`. Pour vérifier le script directement sans modèle :

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## Contrat de fichier

| Aspect | Règle |
|---|---|
| **Chemin** | `<workdir>/.agents/tools/<tool-name>` (sans extension) |
| **Nom d’outil** | Le nom du fichier. Doit correspondre à `[A-Za-z0-9_-]+`. Les noms commençant par `-` ou `.` sont aussi ignorés, comme tout autre caractère invalide (par exemple une extension `.`). |
| **Exécutable** | Sous Unix, doit avoir `chmod +x` ; les fichiers non exécutables sont ignorés (journalisé en debug). Hors Unix (par exemple Windows), la vérification du bit exécutable est contournée : tout fichier existant est traité comme exécutable et le système décide s’il peut tourner. |
| **Shebang** | La ligne 1 peut être un shebang `#!...`. Ignorée à l’analyse de l’en-tête. Utilisez un shebang d’interpréteur pour les scripts texte Unix ; le lancement direct sous Windows ne fournit pas d’adaptateur Bash/shebang. |
| **En-tête** | Bloc de commentaires initial. Les préfixes `#`, `//`, `--` sont reconnus. L’analyse s’arrête au code, à la première ligne vide après le début des commentaires, ou après 80 lignes. |

Utilisez un langage avec un préfixe de commentaire pris en charge et un interpréteur installé. Les exemples ci-dessous utilisent Bash, Python et
Node ; l’exécution directe des scripts dépend de votre plateforme.

## Schéma de l’en-tête

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### Tags

| Tag | Obligatoire | Remarques |
|---|---|---|
| `@description` (ou `@desc`) | oui | Texte libre. Les lignes de suite (sans `@` initial) s’y ajoutent. |
| `@param NAME TYPE DESC` (ou `@arg`) | répétable | Déclare un paramètre. Voir ci-dessous. Les lignes de suite (sans `@` initial) s’ajoutent à sa description. |

Les tags inconnus sont ignorés avec un message dans le journal de débogage, pour que le format puisse évoluer sans casser les outils existants.

### Syntaxe des paramètres

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **Obligatoire** — préfixez le nom par `*` (par exemple `*target`). Cela reflète l’affichage des paramètres obligatoires dans la sortie
  de `/mcp full` d’octomind. Le `*` doit être collé au nom : `*target`, pas `* target`.
- **Optionnel** — sans préfixe. C’est le défaut.
- **TYPE** — `string`, `number`, `integer`, `boolean`, `array` ou `object`. Les alias courants (`str`→string,
  `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object) sont normalisés. Un type omis ou
  inconnu retombe sur `string`.
- **DESCRIPTION** — tout ce qui suit le type, joint par des espaces simples. Affiché dans la documentation des paramètres de l’outil.

Un `*` seul sans nom (par exemple `@param * string ...`) ou une ligne `@param` vide sont ignorés en silence (journalisé en debug).
Si un paramètre semble disparaître, vérifiez que le nom est bien formé.

Exemple avec toutes les variantes :

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### Génération du schéma

L’en-tête est converti en une définition d’outil JSON-Schema standard :

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

Le schéma indique au modèle quelles valeurs envoyer. L’exécuteur local ne valide ni les champs obligatoires ni les types avant de
lancer le script : validez les entrées dans le script. Les paramètres optionnels n’ont pas de valeur par défaut générée ; les tableaux n’ont
pas de schéma d’éléments et les objets pas de schéma imbriqué dans ce format d’en-tête.

## Convention d’appel

Quand le modèle invoque l’outil, octomind lance le script avec :

| Canal | Contenu |
|---|---|
| **stdin** | Objet JSON de tous les paramètres (`{"message":"hi","uppercase":true}`). Une écriture, puis EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | Chaque paramètre dans une variable d’environnement distincte. Chaînes, nombres et booléens prennent leur forme textuelle naturelle ; tableaux et objets sont sérialisés en JSON ; `null` devient une chaîne vide. Seules les clés fournies sont affectées. |
| **env `OCTOMIND_TOOL_NAME`** | Le nom de l’outil, au cas où un binaire en gère plusieurs. |
| **env `OCTOMIND_WORKDIR`** | Le répertoire de travail de la session (aussi le `cwd`). |
| **stdout** | Contenu du résultat montré au modèle. |
| **stderr** | Un stderr non vide est ajouté au résultat sous un marqueur `[stderr]`, même pour une exécution réussie (sortie 0). N’utilisez stderr que pour ce que le modèle doit voir ; n’y laissez pas fuiter de bavardage de progression. |
| **code de sortie** | Non nul → erreur d’outil. Le message est `local tool '<name>' exited with status <code>`, suivi (s’il n’est pas vide) d’un bloc `[stderr]` puis d’un bloc `[stdout]` séparé. |

Choisissez le style d’entrée qui convient au langage. Les scripts Bash lisent en général les variables d’environnement ; les scripts Python analysent souvent le JSON sur stdin.
La charge JSON et les variables des paramètres fournis arrivent à chaque appel. L’enfant hérite aussi de l’environnement parent,
évitez donc d’exporter `OCTOMIND_PARAM_*` globalement. Aucun argument positionnel n’est fourni.

### Exemple Bash (par variables d’environnement)

Enregistrez ceci sous `.agents/tools/greet` et rendez-le exécutable, comme dans le démarrage rapide.

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Exemple Python (JSON sur stdin)

Enregistrez ceci sous `.agents/tools/sum-values` :

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

Par exemple, après l’avoir enregistré :

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

Le résultat est `6`.

### Exemple Node

Enregistrez ceci sous `.agents/tools/capitalize` et rendez-le exécutable :

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## Découverte et cycle de vie

- **Quand** : chaque fois qu’Octomind reconstruit la liste des fonctions disponibles, et de nouveau au routage ou à l’exécution d’un outil local.
  La découverte est un `read_dir` plus l’analyse des en-têtes ; il n’y a pas de cache.
- **Où** : le **répertoire de travail courant de la session**. Si l’outil workdir change de répertoire en cours de session, la
  liste d’outils du tour suivant reflète le nouvel emplacement.
- **Toujours actifs** : ajoutés automatiquement à la liste d’outils de chaque rôle. Il n’y a aucune entrée `[[mcp.servers]]` à ajouter ni
  filtre `allowed_tools` : les outils locaux sont par conception indépendants des rôles (même forme que `OCTOMIND_SKILLS`, mais pilotée par la
  présence des fichiers et non par l’environnement).
- **Conflits de noms** : si un outil local porte le même nom qu’un outil d’un serveur du rôle, le démarrage de la session échoue
  avec `Duplicate tool names` et nomme les deux sources ; renommez le script. Si le nom correspond à un outil ajouté pendant la
  session, l’outil ajouté l’emporte. Vous ne pouvez pas détourner `shell` par accident en nommant un script `shell`.
- **Rechargement à chaud** : modifiez et enregistrez ; l’exécution relit le script, et la prochaine reconstruction de la liste des fonctions annonce le
  schéma à jour. Aucun redémarrage de session n’est nécessaire.

## Erreurs et cas limites

| Symptôme | Cause | Correction |
|---|---|---|
| L’outil n’apparaît pas sous le serveur `local` dans `/mcp` | Non exécutable (Unix) | `chmod +x .agents/tools/<name>` |
| L’outil n’apparaît pas sous le serveur `local` dans `/mcp` | En-tête sans `@description` | Ajoutez la ligne ; le journal de débogage montre `parse … failed: missing @description` |
| L’outil n’apparaît pas sous le serveur `local` dans `/mcp` | Le nom de fichier contient `.` (par exemple `mytool.sh`) ou commence par `-`/`.` | Retirez l’extension et la ponctuation initiale : `mytool` |
| La sortie contient des caractères de remplacement | Un stdout binaire ou non UTF-8 est décodé avec pertes | Renvoyez du texte UTF-8 ; le JSON est optionnel |
| L’outil dépasse le délai | Délai de 300 secondes d’attente de sortie après l’envoi sur stdin ; non configurable pour les outils locaux | Accélérez le script ou découpez en plusieurs appels |
| Les valeurs des paramètres semblent fausses | Le script a supposé leur présence ou leur type sans les valider | Marquez les champs obligatoires du schéma et validez les entrées dans le script |

Le minuteur de 300 secondes encadre l’attente de la sortie, pas les tentatives de lancement ni les écritures sur stdin. En cas de dépassement ou d’annulation, le processus enfant
direct est tué quand son descripteur est libéré ; le nettoyage de l’arbre des processus descendants n’est pas garanti. Gardez les scripts bornés et lisez stdin quand
vous acceptez de grosses charges JSON.

Pour voir pourquoi certains fichiers ont été ignorés à la découverte, montez le niveau de journalisation avec la configuration `log_level = "debug"`, la
commande de session `/loglevel debug` ou la configuration du traçage. `--log-level` appartient à `octomind config` et persiste
le réglage.

```text
/loglevel debug
/mcp full
/loglevel info
```

Pour persister la journalisation de débogage aux démarrages suivants :

```bash
octomind config --log-level debug
```

## Remarques de sécurité

Les outils locaux sont du **code arbitraire sur le disque** : par définition, ils tournent avec les mêmes privilèges qu’octomind. L’intention est
« l’auteur du projet a écrit ces scripts et les a committés dans le dépôt ». Traitez `.agents/tools/` comme les
`scripts:` de `package.json` ou un `Makefile` : faites confiance à la source.

Si vous récupérez un projet tiers qui livre des outils locaux, auditez-les avant de laisser le modèle les appeler.
La découverte n’annonce que les schémas ; un script d’outil sélectionné tourne ensuite avec les privilèges du processus Octomind.

## Comparaison

| Besoin | Utiliser |
|---|---|
| Injecter des *instructions* métier dans le contexte | [Compétences](15-skills.fr.md) |
| Une *action* ponctuelle propre au projet (publier, lint, récupérer des données internes) | **Outils locaux** |
| Outil réutilisable entre projets avec schéma, prompts, logique à plusieurs étapes | Écrire un tap avec un serveur MCP |
| Outil qui a besoin d’un processus de longue durée | Serveur MCP externe `stdio`/`http`, configuré dans `[[mcp.servers]]` |

## Références dans le code source

| Surface | Source |
|---------|--------|
| En-tête, schéma, découverte, exécution | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| Enregistrement et routage | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| Commandes d’inspection et de journalisation | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## Voir aussi

- [Compétences](15-skills.fr.md)
- [Outils MCP](07-mcp-tools.fr.md)
- [Garde-fous](18-guardrails.fr.md)
- [Système de taps](../integration/04-tap-system.fr.md)
