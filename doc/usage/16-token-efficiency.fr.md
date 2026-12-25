# Efficacité en tokens : réduire la consommation de tokens et le coût des LLM

Réduisez les tokens d’un LLM : ciblez les schémas d’outils avec les capacités à la demande et examinez le contexte qu’envoie votre session. Ce guide
couvre l’activation à l’exécution, l’éviction d’outils (les décharger à nouveau) et les limites de ces mécanismes.

## Pour commencer

Partez d’un rôle qui a les outils runtime, examinez sa surface actuelle, puis demandez la capacité dont vous avez besoin :

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

Les capacités sont des ensembles issus des taps installés. Charger moins d’ensembles optionnels peut réduire le contexte des schémas d’outils ; le gain
dépend des schémas réels. Les serveurs statiques d’un rôle restent hors de l’éviction à l’exécution.

## Configurer l’activation

Ce sont des réglages à la racine ; placez-les avant toute table TOML de votre configuration existante :

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| Réglage | Défaut livré | Usage |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | Comparer l’intention du nouveau message aux déclencheurs des capacités avant les requêtes |
| `mcp_response_tokens_threshold` | `20000` | Limiter le contexte d’un résultat d’outil |
| `max_session_tokens_threshold` | `300000` | Plafond de contexte de session configuré, aussi borné par la capacité du modèle |

Pour la compression de l’historique, voir [Compression](08-compression.fr.md). La condensation des résultats d’outils trop gros est faite par le plugin
Besydr, pas par Octomind ; voir [Plugin Besydr](14-supervisor.fr.md) et [la mécanique de Besydr](https://besydr.com/docs/mechanics).
L’éviction de capacités ne réduit pas le texte de la conversation passée.

### Anatomie d’une capacité

Chaque capacité se compose de deux sortes de fichiers :

- **`config.toml`** : métadonnées de la capacité, communes à tous les fournisseurs. Contient le tableau **obligatoire** `triggers = [...]`
  (les phrases qui pilotent l’activation automatique et `discover`) et un tableau **optionnel** `domains = [...]` (les espaces de noms
  qui peuvent la charger ; un espace de noms est le tag d’agent sans son `:<variant>`). Si `config.toml` manque ou n’a pas de tableau `triggers` de chaînes non vide, la capacité ne
  se résout pas.
- **`<provider>.toml`** : le câblage MCP propre à un fournisseur : `[[mcp.servers]]`, `server_refs`, `allowed_tools` et `[deps]`.
  Le nom du fournisseur vient de la table de configuration `[capabilities]` (`<name> = "<provider>"`) et vaut par défaut le littéral
  `default`, le fichier de repli est donc `default.toml`.

Les déclencheurs vivent dans `config.toml`, jamais dans le fichier du fournisseur. Par exemple, dans un tap local qui vous appartient, créez
`project-tools/capabilities/project-read/config.toml`. Créez d’abord son répertoire :

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

Pour un exécutable `octofs` installé dans le PATH, `project-tools/capabilities/project-read/default.toml` peut contenir :

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

Ici, `[roles.mcp]` est le schéma du fichier fournisseur de capacité ; ce n’est pas une déclaration de rôle dans votre configuration. Enregistrez
le répertoire de tap contenant ces fichiers, puis démarrez une nouvelle session :

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

Les références nommées peuvent être nues (`project-read`), épinglées au tap de base (`octomind/memory-read`) ou épinglées à
l’organisation d’un tap connecté (`myorg/project-read`). Le premier tap connecté de cette organisation gagne. Les surcharges de fournisseur
dans `[capabilities]` utilisent le nom nu, même pour les références épinglées. Pour choisir explicitement le fournisseur `default.toml`
de l’exemple :

```toml
[capabilities]
project-read = "default"
```

## L’outil `capability`

Un outil MCP `runtime` intégré. Le serveur `runtime` héberge `mcp`, `skill` et `capability` ; `orchestration`
héberge `tap`, `schedule` et `monitor` ; `core` expose `recall` sous condition. La planification n’est pas un outil : un plugin s’en charge
(voir [Plugin Besydr](14-supervisor.fr.md)).

| Action | Description |
|--------|-------------|
| `list` | Montrer toutes les capacités installées (du domaine courant). Les actives sont marquées. |
| `discover` | Recherche sémantique : `intent="read project files"` note les capacités par similarité de déclencheurs, écarte tout ce qui est au niveau ou sous un plancher de bruit de cosinus 0,2 et renvoie au plus les 5 premières. |
| `enable` | Enregistrer et connecter les serveurs MCP d’une capacité. Les outils deviennent disponibles aux requêtes suivantes. |
| `disable` | Retirer l’activation à l’exécution et ses apports d’outils ; les serveurs partagés ou statiques restent activés. |

Passez un objet d’arguments par appel à l’outil MCP `capability`. Les exemples enable/disable utilisent la capacité locale
`project-read` ci-dessus :

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` et `disable` sont idempotents. L’activation automatique et le préchargement par l’environnement utilisent ce registre d’exécution. Les capacités
déclarées par des compétences suivent une autre voie de chargement de serveurs et de compte de références. La limite de quatre capacités actives en mode direct
(`mcp.code_mode = false`, voir [Éviction LRU](#éviction-lru)) ne les régit pas. LRU signifie « la moins récemment utilisée ».

**Domaines.** Le listage, la découverte et une nouvelle activation par nom sont limités au *domaine* de la session courante : le nom
du tag du rôle actif sans son `:<variant>` (par exemple `developer` pour `developer:acme`). Une capacité avec une liste `domains` non vide n’est
visible que des rôles de ces domaines ; une liste vide signifie universelle. `list` et `discover` omettent en silence les capacités
hors domaine, et `enable` **échoue net** pour elles (avec une erreur qui nomme le rôle à lancer). Voir [Filtrage
par domaine](#filtrage-par-domaine) ci-dessous.

### Ce que fait réellement « activer »

Pour chaque bloc `[[mcp.servers]]` du `<provider>.toml` résolu de la capacité :

1. Calculer un filtre d’outils par serveur d’après les `allowed_tools` de la capacité : les préfixes d’espace de noms (`playwright:*`) sont
  réduits aux noms nus (`*`) ; les motifs visant d’autres serveurs sont écartés.
2. Bifurquer selon que le serveur est déjà dans la configuration **statique** du rôle :
   - **Déjà statique** (les `capabilities = [...]` du manifeste de l’agent l’ont apporté au démarrage) : le serveur tourne
     déjà, on ne le réenregistre pas. On étend plutôt le filtre effectif par serveur du rôle par
     `runtime_overlay::set_capability_extras` et on enregistre les outils nommés de cette capacité dans la carte globale pour que le routage les
     atteigne. Comme le serveur appartient au rôle, l’éviction ne le démonte jamais : seuls les outils ajoutés par la surcouche de cette capacité
     sont retirés.
   - **Entièrement dynamique** (la capacité a apporté le serveur à l’exécution) : l’enregistrer dans le registre dynamique, et
     `dynamic::enable_server` le connecte, récupère sa liste d’outils, applique le filtre et enregistre les outils obtenus.
3. La capacité est notée dans l’ensemble actif avec ses enregistrements `(server, tools)`. Seul le mode direct note `last_used`.

Les capacités sans bloc `[[mcp.servers]]` mais avec une liste `[deps].require` non vide sont des capacités d’outillage (par exemple
`programming-nodejs`) : l’activation lance les installateurs de dépendances et *c’est* l’activation. Elles sont suivies dans le registre actif avec une liste de serveurs vide.

## Activation automatique déterministe

Demander au modèle « as-tu besoin d’un outil de base de données ? » avant chaque tour coûterait un tour de routage par message. Au lieu de cela,
Octomind encode le message de l’utilisateur en embedding et le compare aux déclencheurs rédigés à la main dans le `config.toml` de chaque capacité.
Aucun LLM dans la boucle de routage.

### Quand elle tourne

Dans `prepare_for_api_call`, pendant la préparation de la requête (l’activation elle-même exige une nouvelle intention de l’utilisateur) :

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`auto_capabilities = true` dans `default.toml` est l’interrupteur maître de toute cette voie. Mettez `false` pour désactiver la voie
automatique d’avant requête. Les appels enable par nom, le préchargement par l’environnement, les capacités déclarées par des compétences et l’action explicite
d’intention de capacité de `tap` restent des voies d’activation distinctes. Cette dernière accepte cet objet d’arguments sur l’outil MCP `tap`
et évalue compétences et capacités pour le prompt fourni :

```json
{"action":"capability","prompt":"read the project source files"}
```

C’est une non-opération silencieuse quand :

- `config.auto_capabilities` vaut `false` (tout l’appel dépend de l’interrupteur maître).
- Le dernier message de la session n’est pas un nouveau message utilisateur (par exemple en pleine boucle d’outils).
- Le message nettoyé a moins de `MIN_INTENT_NON_WS_CHARS` (8) caractères non blancs : les courts
  acquiescements comme `ok` ou `do it` sont supprimés car ils donnent des embeddings bruités qui peuvent franchir le seuil
  contre un déclencheur sans rapport par coïncidence.
- Le modèle d’embeddings local (`muvon/octomind-embed`) n’est pas encore prêt (encore en téléchargement à la première exécution).
- Aucune capacité inactive admissible n’a de déclencheurs avec toutes les variables d’environnement requises.
- Aucun score ne franchit le filtre.

### Comment elle décide

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| Constante | Valeur | Rôle |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | Moyenne minimale des 3 meilleurs cosinus pour une activation automatique. |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | Écart requis entre le premier et le deuxième. Évite d’activer un concurrent presque à égalité. |
| `AUTO_ACTIVATE_TOP_K` | `3` | Nombre de déclencheurs moyennés par capacité. La moyenne des meilleurs lisse un déclencheur bruité tout en récompensant ceux alignés par l’auteur de la capacité. |

Ce sont des constantes de compilation dans `src/mcp/runtime/capability.rs` ; les données de test du routage sont dans
`src/mcp/runtime/capability_inline_tests.rs`.

### Pourquoi la marge compte

Deux capacités de base de données peuvent dépasser le seuil tout en restant trop proches pour choisir avec confiance. Le filtre de marge
fait **s’abstenir** le système dans ces cas. L’utilisateur (ou l’agent à un tour ultérieur par `capability(action="discover")`)
fournit le signal qui départage.

### Pourquoi des déclencheurs et pas des descriptions

Les descriptions sont écrites pour des humains et emploient un langage de domaine abstrait (« adaptateur PostgreSQL pour requêtes
relationnelles »). Les messages des utilisateurs sont concrets et verbaux (« je veux regarder la requête lente sur notre Postgres de prod »).
Des exemples de déclencheurs rédigés à la main (« query a postgres database », « EXPLAIN ANALYZE a slow postgres query », « look at the
postgres schema ») ressemblent à ce que les utilisateurs tapent, la moyenne des meilleurs cosinus sur ces exemples correspond donc mieux à un message.

## Filtrage par domaine

Une capacité peut déclarer des `domains = [...]` optionnels dans son `config.toml`. Le **domaine de session** est l’espace de noms du
tag du rôle actif : l’agent `developer` et ses variantes tournent dans le domaine `developer`. La règle est simple :

- **`domains` vide** → universelle. Disponible dans tous les rôles (typique des utilitaires de système de fichiers).
- **`domains` non vide** → la capacité n’est disponible que si le domaine de session est dans la liste.

L’outil capability applique le filtrage par domaine sur ces voies ; le chargement de serveurs déclaré par des compétences est une voie distincte :

- `capability(action="list")` et `capability(action="discover")` omettent en silence les capacités hors domaine.
- L’activation automatique écarte les capacités hors domaine *avant* d’encoder leurs déclencheurs : un message `developer` ne peut donc
  jamais activer par accident une capacité du domaine `medical`.
- `capability(action="enable")` **échoue net** pour une capacité hors domaine avec une erreur comme `Capability 'X' is bound to
  domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to
  access it.`
- Le chargement au démarrage par `OCTOMIND_CAPABILITIES` (ci-dessous) passe par la même voie `enable`, il est donc filtré aussi.

Quand aucun domaine n’est défini (début d’initialisation, appels d’outils hors session), seules les capacités universelles survivent : lecture stricte
de « une capacité restreinte par domaine a besoin d’un contexte de domaine connu ».

## Éviction LRU

Avec `mcp.code_mode = true` (défaut), les outils externes restent dans le catalogue des scripts jusqu’à leur désactivation ou la fin de la session.
Un long index d’outils se replie en liste de serveurs avec `search_tools` ; activer une autre capacité n’en évince aucune.

Avec `mcp.code_mode = false`, les outils externes sont envoyés comme définitions directes. L’ensemble actif a un plafond souple de quatre capacités
d’exécution : en activer une cinquième désactive la **moins récemment utilisée**. Il n’y a pas de minuteur d’inactivité.

### Serveurs partagés et statiques

Les capacités peuvent partager un serveur avec des filtres d’outils disjoints. En désactiver une retire ses noms d’outils notés et garde activé un
serveur référencé. Des noms d’outils qui se chevauchent ne sont pas une garantie de propriété par outil.

Chaque `CapState` note `server_tools: Vec<(String, Vec<String>)>` : la liste précise des noms d’outils nus que *cette*
capacité a enregistrés sur chaque serveur sous-jacent. L’éviction (et `disable` explicite) calcule un compte de références sur l’ensemble
actif :

- **désactiver le serveur = oui** → le serveur n’est *pas* dans la configuration statique du rôle **et** aucune autre capacité active ne le référence.
  Le serveur est marqué désactivé, son cache de fonctions vidé et les outils notés désenregistrés. Cette voie ne
  garantit pas l’arrêt immédiat du processus.
- **désactiver le serveur = non** → une autre capacité active référence encore ce serveur, **ou** il est déclaré dans la
  configuration statique du rôle. Seuls les outils de **cette** capacité sont retirés de `TOOL_MAP` ; le serveur reste activé et son processus
  continue.

Un serveur présent dans la configuration statique du rôle n’est donc **jamais démonté** par l’éviction ni `disable` : `kill = !static_owned
&& refcount == 0`. La capacité n’avait ajouté qu’un filtre de surcouche et quelques entrées de la carte d’outils à un serveur que le rôle
possède déjà ; ces outils sont retirés et le serveur reste activé.

La décision se prend par couple (capacité, serveur), calculée de façon atomique sous un unique verrou d’écriture du registre, les comptes de références ne
voient donc jamais un état partiel. Les auteurs de taps peuvent ainsi découper une grosse capacité en sous-capacités ciblées (`filesystem` +
`filesystem-edit`, `memory` + `memory-knowledge`, `codesearch` + `codesearch-structural` + `codesearch-graph`) tout en
gardant les serveurs référencés par d’autres ensembles, même quand ils pointent tous vers le même binaire de serveur MCP.

### Ce que veut dire « utilisée récemment »

En mode direct, le routage rafraîchit la récence après l’activation :

- chaque exécution dont le résultat du distributeur externe est `Ok(McpToolResult)` vérifie si l’outil vient d’une
  capacité adossée à un serveur dynamique.
- si oui, le `last_used` de la première entrée correspondante passe à `Instant::now()`.
- une erreur au niveau de l’outil est elle-même un `Ok(McpToolResult { is_error: true, ... })`, elle rafraîchit donc aussi la récence. Seul un
  `Err` de routage ou d’exécution saute ce marquage.

Le marquage parcourt le registre actif de la session. L’usage d’un serveur partagé marque la première entrée correspondante, pas
nécessairement chaque capacité de ce serveur ; un routage purement statique ne rafraîchit pas ce crochet de serveur dynamique.

### Déroulement d’une éviction

Quand une nouvelle activation d’exécution arrive au plafond souple, le registre retire l’entrée la moins récemment utilisée, efface sa
surcouche de serveur statique et désactive les outils notés. La nouvelle activation a ensuite lieu. L’activation par dépendances seules utilise
la même étape d’éviction. Désactiver des outils ne désinstalle pas les paquets de dépendances.

### Limites

- **Idempotent sous le plafond.** Non-opération bon marché tant que les `MAX_ACTIVE_CAPS` places ne sont pas pleines.
- **Une éviction par activation.** Correspond au schéma d’appel (chaque nouvelle activation se fait sa place) ; aucune boucle
  nécessaire.
- **À la demande seulement.** Ni minuteur d’arrière-plan, ni nettoyage d’inactivité. Une capacité inutilisée à 4/4 reste active indéfiniment,
  jusqu’à ce qu’une 5ᵉ activation chasse la moins récente.
- **Tolérant aux échecs.** L’échec de désactivation d’un serveur est journalisé sans bloquer la nouvelle activation. Au pire : la
  capacité est retirée de l’ensemble actif tandis qu’un serveur reste activé, préférable à un refus d’activer.
- **Les serveurs statiques sont protégés.** Un serveur déclaré dans la configuration statique du rôle n’est jamais tué par l’éviction ni
  `disable`, même à compte de références 0 : seuls les outils de surcouche de la capacité sont retirés de `TOOL_MAP`.
- **Les capacités préchargées au démarrage ne sont pas suivies.** Tout ce qui est résolu du manifeste de l’agent au démarrage est fusionné dans la
  configuration effective du rôle et se comporte comme un serveur MCP ordinaire. Le registre LRU ne régit que les capacités activées à l’exécution.

## Notes d’exploitation

- **Journaux.** L’activation automatique journalise en `info` (`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`). L’éviction
  journalise en `info` (`capability LRU evicted: 'X' (N server-tool-group(s) processed)`). Le préchauffage du modèle d’embeddings et les sauts
  silencieux (dont intention trop courte et domaine) journalisent en `debug`.
- **Découvrir ce qui est installé.** `capability(action="list")` montre tout ce qui est disponible dans le domaine courant avec des
  marques pour les actives. `capability(action="discover", intent="read project files")` classe les capacités du domaine par similarité de
  déclencheurs, écarte les scores au niveau ou sous le plancher de bruit de 0,2 et en renvoie jusqu’à 5. `discover` repose uniquement sur les embeddings : il n’y a
  pas de repli par mots-clés, il échoue donc si le modèle d’embeddings est encore en téléchargement.
- **Les compétences peuvent tirer des capacités.** Les capacités déclarées par des compétences chargent leurs serveurs par leur propre voie de compte de références, hors
  de la LRU d’exécution. Voir [Compétences](15-skills.fr.md#chargement-automatique-des-capacités).
- **Chargement forcé au démarrage.** `OCTOMIND_CAPABILITIES=project-read octomind run developer` active de force les
  capacités listées au début de la session. Chaque élément séparé par des virgules doit être un nom de capacité installée ou une référence
  qualifiée par tap prise en charge ; aucune résolution floue, par nom d’outil ou de fournisseur. L’activation passe toujours par les
  contrôles d’environnement et de domaine et, en mode direct, la LRU ; les échecs sont journalisés et sautés.
- **Interrupteur maître.** `auto_capabilities = true` (défaut de `default.toml`) régit toute la voie d’activation automatique ;
  mettez `false` pour désactiver cette voie d’avant requête.
- **`MAX_ACTIVE_CAPS = 4`** est une constante de compilation dans `src/mcp/runtime/capability.rs`. Elle ne borne les capacités activées à l’exécution
  qu’en mode direct ; le nombre exact d’outils exposés dépend toujours du schéma de chaque serveur en marche.
- **Réactivation à la prochaine correspondance.** Les capacités évincées peuvent être réactivées aussitôt si le message suivant ou un appel
  `enable` les demande. L’éviction retire l’état d’activation et d’outils ; les embeddings des déclencheurs restent en cache.

## Intuition du coût en tokens

En mode direct, chaque tour porte les définitions des outils actifs. En mode code, les outils externes contribuent à
l’index de `code` au lieu d’ajouter une définition par outil.

Comparez la surface et l’usage pendant votre session :

```text
/mcp full
/usage
/info
```

Ces commandes montrent les outils disponibles et l’utilisation mesurée ; elles ne prédisent pas un gain fixe de tokens pour une capacité. Le plafond souple de quatre
entrées couvre les capacités activées à l’exécution d’une session en mode direct, pas tous les outils. Les serveurs statiques et ceux chargés par des compétences
peuvent exposer des outils en plus.

## Questions fréquentes

**Pourquoi rien ne s’est-il activé ?** Formulez une demande précise, examinez les scores de débogage et vérifiez le domaine et les variables d’environnement
requises. Les correspondances presque à égalité s’abstiennent ; nommez une capacité connue pour l’activer explicitement. `discover` a besoin des embeddings ;
`list` et `enable` par nom n’ont pas besoin de score de similarité.

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**Comment précharger la capacité d’exemple ?** Après avoir enregistré le tap ci-dessus :

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

Une capacité chargée par l’environnement ne compte dans la LRU d’exécution qu’en mode direct. Les capacités du manifeste d’agent deviennent des serveurs statiques du rôle.

## Où chercher (carte du code)

| Sujet | Fichier |
|---------|------|
| Registre actif, éviction, notation, activation automatique | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| Crochet de marquage dans le routage des outils | [src/mcp/mod.rs](../../src/mcp/mod.rs) (autour de `try_execute_tool_call`) |
| Site d’appel de l’activation automatique | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| Activation, désactivation et désenregistrement de serveurs | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| Extension du filtre de serveur statique | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| Filtre de domaine | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain` ; [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| Modèle d’embeddings | [src/embeddings/mod.rs](../../src/embeddings/mod.rs) (`muvon/octomind-embed`, modèle local interne via octolib) |
| Analyse TOML des capacités (`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`, `parse_capability_toml`, `list_all_capabilities` |
| Interrupteur maître et filtre d’intention | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) ; [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Arborescence des taps (répertoire des capacités) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.fr.md) |

## Voir aussi

- [Référence des outils MCP](07-mcp-tools.fr.md) : référence complète des outils intégrés.
- [Compétences](15-skills.fr.md) : les compétences peuvent déclarer des capacités à charger automatiquement.
- [Système de taps](../integration/04-tap-system.fr.md) : où vivent les capacités sur le disque.
- [Rôles](06-roles.fr.md) : surface d’outils de base de chaque rôle avant l’activation à l’exécution.
