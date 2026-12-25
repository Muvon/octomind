# Serveurs MCP dynamiques : ajouter des serveurs MCP à l’exécution

L’outil intégré `mcp` connecte et gère des serveurs d’outils MCP pendant une session en cours, quand il vous faut plus d’outils en pleine
tâche. Ce guide s’adresse à ceux qui veulent décider quelles connexions garder pour les sessions futures.

## Pour commencer

L’outil `mcp` vit dans le serveur MCP intégré `runtime`. Votre rôle doit inclure ce serveur et autoriser `runtime:mcp` ou
`runtime:*`. Parmi les agents du tap intégré, `octomind` l’a ; l’agent `assistant` par défaut ne l’a pas.

```bash
octomind run octomind
```

Demandez à l’IA d’examiner ses serveurs avant d’en ajouter un :

```text
List your MCP servers and tell me which are enabled.
```

L’IA appelle `mcp` avec cet objet d’arguments JSON. Les exemples JSON ci-dessous sont des arguments d’outil, pas des commandes shell ni des commandes
slash.

```json
{
  "action": "list"
}
```

Le résultat sépare `Configured servers:` de `Dynamic servers:`. Les lignes configurées incluent un type de serveur et une étiquette
`active` ; les lignes dynamiques montrent l’état activé ou désactivé. Les deux incluent le filtre d’outils stocké et la marque de persistance.
L’étiquette `active` d’un serveur configuré n’est pas une sonde d’état en direct ; utilisez `/mcp health` pour diagnostiquer les connexions. Les inventaires réels
dépendent de votre rôle, de vos taps et de votre configuration.

## Connecter un serveur

`add` enregistre un serveur sans le connecter ; `enable` se connecte, découvre ses outils et les expose à l’IA. Les enregistrements
dynamiques appartiennent à la session courante.

### Serveurs stdio (outils locaux)

Avec `octocode` installé et disponible dans le PATH du processus Octomind, demandez :

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

Les appels `mcp` correspondants sont :

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

Ceci utilise les arguments de lancement d’Octocode montrés dans le modèle de configuration par défaut. Ne supposez pas un nombre ou un ensemble fixe
d’outils : utilisez les noms renvoyés par `enable` ou examinez `/mcp list`.

`timeout_seconds` est optionnel et vaut **30** par défaut. Pour les appels d’outils, c’est une échéance d’inactivité remise à zéro par la progression MCP.
Ne l’augmentez que si un serveur ne peut pas signaler de progression ni renvoyer de tâche pour un travail long et borné.

### Serveurs HTTP

Pour un serveur MCP que vous faites déjà tourner à `http://localhost:3000/mcp`, utilisez ces arguments. Remplacez l’URL par le véritable
point d’accès MCP de votre serveur ; l’URL d’une API REST ordinaire ne suffit pas.

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

L’outil dynamique n’accepte pas `headers`, `env` ni `cwd`. Si le serveur a besoin de valeurs particulières pour ces champs, définissez-le
plutôt en TOML. Par exemple, placez ceci dans un fichier `.toml` du répertoire de configuration et redémarrez avec le rôle correspondant.
Fournissez `MY_MCP_TOKEN` dans l’environnement avant de démarrer Octomind.

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` compare exactement le nom complet du rôle. Voir la [Référence de
configuration](../reference/03-config-reference.fr.md) pour la configuration des serveurs statiques.

### Filtrage des outils

Passez le filtre voulu à `enable`, avec les noms réels de l’inventaire du serveur. Par exemple, si le serveur annonce
`semantic_search`, ceci n’expose que cet outil :

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

Un `*` final correspond à un préfixe de nom ; `tools: []` expose l’inventaire complet. Chaque `enable` ajoute aux outils déjà
exposés, donc pour réduire l’ensemble, faites d’abord `disable` sur le serveur :

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

Le chemin de connexion dynamique actuel applique le filtre fourni à `enable`. Une valeur `tools` fournie à `add` est stockée
dans la configuration du serveur mais n’est pas appliquée à elle seule par le `enable` dynamique. De plus, un filtre de `enable` n’est pas réécrit
dans cette configuration stockée : `persist` sauvegarde la configuration telle que `add` l’a enregistrée, pas le filtre temporaire. Pour une
restriction persistante, incluez `tools` dès le premier enregistrement du serveur et passez le même filtre à `enable`. Par
exemple, utilisez ce `add` à la place de celui sans restriction ci-dessus :

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

Vérifiez l’inventaire de la session suivante après la persistance.

## Persister ou déconnecter un serveur

Si un serveur s’avère utile, persistez-le :

```json
{
  "action": "persist",
  "name": "octocode"
}
```

Cela écrit `mcp-octocode.toml` dans le répertoire de configuration d’Octomind. Cela marche aussi pour les serveurs chargés par la configuration.

| État au moment de la persistance | `auto_bind` enregistré |
|---|---|
| Activé, avec un rôle courant | Le nom exact du rôle courant |
| Désactivé | Effacé ; des `server_refs` de rôle explicites peuvent encore sélectionner le serveur |

Le répertoire de configuration est `~/.local/share/octomind/config` sous macOS/Linux et `%LOCALAPPDATA%/octomind/config` sous Windows.
Si `OCTOMIND_DATA_DIR` est définie, c’est `$OCTOMIND_DATA_DIR/config`. `persist` y écrit toujours, même quand
`OCTOMIND_CONFIG_PATH` fait charger un autre répertoire au démarrage. Utilisez le répertoire de données normal pour tester la persistance :

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

Les fichiers `mcp-*.toml` persistés se chargent après les fichiers de configuration ordinaires et remplacent les serveurs de même nom. Désactiver un serveur
n’affecte que la surface d’outils en cours ; cela ne réécrit pas la configuration enregistrée :

```json
{
  "action": "disable",
  "name": "octocode"
}
```

Pour ne plus utiliser le serveur et supprimer la surcharge enregistrée, appelez ces actions séparément :

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` ne supprime que `mcp-octocode.toml` ; il ne déconnecte pas le serveur en cours et ne retire pas les déclarations des autres
fichiers de configuration. `remove` désenregistre une entrée dynamique et nettoie son processus, mais ne supprime pas le TOML enregistré.

## Questions fréquentes

**Pourquoi ne puis-je pas taper `/mcp add` ?** L’outil `mcp` gère les serveurs. La commande humaine `/mcp` les examine et ne prend en charge
que `info` (par défaut), `list`, `full`, `health`, `dump` et `validate` :

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**Pourquoi l’activation échoue-t-elle ou n’expose-t-elle aucun outil ?** Vérifiez l’exécutable et les arguments pour stdio, ou le vrai point d’accès MCP et
l’authentification pour HTTP. Utilisez `/mcp health` et `/mcp full`, et comparez les chaînes de filtre aux noms d’outils renvoyés. Si
`mcp` lui-même manque, vérifiez les `server_refs` et `allowed_tools` du rôle pour l’accès à `runtime`. Un agent de tap a besoin de la capacité
`runtime`.

**Pourquoi le serveur est-il revenu à la session suivante ?** `disable` et `remove` ne changent pas la configuration enregistrée. Retirez la surcharge
persistée avec `unpersist`, et cherchez d’autres déclarations ou références de rôle explicites.

## Référence de la gestion MCP

| Action | Arguments en plus de `action` | Effet |
|---|---|---|
| `list` | Aucun | Affiche les serveurs configurés et dynamiques avec leur état |
| `add` | `name`, `server_type` ; `command` pour stdio, `url` pour HTTP | Enregistre sans connecter ; `args`, `tools`, `timeout_seconds` optionnels |
| `enable` | `name`, `tools` optionnel | Connecte et active les outils découverts avec le filtre fourni |
| `disable` | `name` | Désactive les outils en gardant l’enregistrement |
| `remove` | `name` | Retire un enregistrement dynamique ; ne modifie pas les fichiers de configuration |
| `persist` | `name` | Enregistre la configuration, en définissant ou effaçant `auto_bind` |
| `unpersist` | `name` | Supprime la surcharge `mcp-<name>.toml` correspondante |

Pour créer des agents pendant une session, utilisez `tap` avec `action="create"` ; voir
[Délégation multi-agents](05-multi-agent-delegation.fr.md) pour la mise en place et l’exécution des agents.

Implémentation : [gestion des serveurs à l’exécution](../../src/mcp/runtime/dynamic.rs), [inventaire et filtrage des
outils](../../src/mcp/server.rs) et [sélection par rôle et serveur](../../src/config/mcp.rs).

## Voir aussi

- [Référence de configuration](../reference/03-config-reference.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Délégation multi-agents](05-multi-agent-delegation.fr.md)
