# Référence des variables d’environnement

Configurez des identifiants, déplacez l’état ou diagnostiquez le démarrage et les scripts avec les variables d’environnement de cette référence.
Elle recense les variables qu’Octomind lit lui-même (dans `src/`), celles que lit sa bibliothèque de modèles et celles
que seuls les builds et les tests utilisent.

## Pour commencer

```bash
octomind login
octomind run
```

Pour une clé de fournisseur que vous gérez vous-même, placez sa valeur dans l’environnement ou dans `.env`, puis choisissez un modèle
correspondant. `octomind config` montre la présence et la source de l’identifiant sans afficher la clé.

## Prise en charge des fichiers .env

Octomind charge automatiquement les fichiers `.env` au démarrage, à la place d’exporter des variables dans votre shell. C’est
utile pour les clés d’API :

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

Deux emplacements de `.env` sont chargés, dans l’ordre de priorité (le dernier gagne) :

1. **Portée utilisateur** : `<config_dir>/.env` dans le répertoire de configuration partagé (sous `OCTOMIND_DATA_DIR` ou la racine de données standard, indépendamment de `OCTOMIND_CONFIG_PATH`). Partagé entre tous les projets.
2. **Local au projet** : `./.env` dans le répertoire de travail courant. Remplace le fichier de portée utilisateur.

Les variables d’environnement du système sont la base ; les deux fichiers `.env` les remplacent.

Comportements clés :

- **`.env` remplace l’environnement système.** Quand une variable est définie des deux côtés, la valeur du `.env` gagne.
- **Le `.env` du projet remplace celui de l’utilisateur.** Une clé définie dans le répertoire de travail l’emporte sur la même clé du répertoire de configuration partagé.
- **Les valeurs vides comptent comme « non définies ».** Une variable dont la valeur est vide (ou faite d’espaces) est signalée `NotFound` à la détection de source des clés d’API, mais elle écrase quand même une valeur précédente. Les fournisseurs n’ont pas tous à traiter une chaîne vide comme absente.
- **Suivi des sources.** Les lignes d’état des identifiants dans `octomind config` montrent si chaque variable vient de l’environnement système (`System`) ou d’un fichier `.env` (`DotEnv`). Octomind compare les valeurs avant et après le chargement de `.env`,
  une valeur `.env` identique est donc toujours signalée avec la source d’environnement d’origine.

`YOUR_PROVIDER_KEY` est l’identifiant que vous obtenez auprès de ce fournisseur. L’analyse du `.env` a lieu avant le chargement de la CLI et de la configuration ;
les erreurs d’analyse affichent un avertissement et interrompent les étapes dotenv restantes. Définissez `OCTOMIND_DATA_DIR` dans l’environnement de lancement si
vous voulez qu’il choisisse l’emplacement du `.env` utilisateur.

## Clés d’API

Toutes les clés d’API sont lues dans des variables d’environnement, pour des raisons de sécurité. **Ne mettez jamais de clés d’API dans les fichiers de configuration** : la commande `octomind
config --api-key provider:key` est volontairement refusée à l’exécution (« API keys can no longer be set in config
file for security reasons ») et vous dit d’exporter la variable d’environnement correspondante.

Les variables des fournisseurs sont lues par octolib, la bibliothèque de modèles qu’utilise Octomind (version 0.62.3, via
[providers.rs](../../src/providers.rs)). Les noms ci-dessous sont explicites par fournisseur, pas une règle universelle de préfixe
en majuscules. Les clés sont lues lors des contrôles d’identifiants et des requêtes. Les surcharges d’URL sont lues à la construction des requêtes,
sauf les réglages des backends CLI, capturés à la construction du backend.

### Identifiants des fournisseurs

Obligatoires sauf mention contraire ; des identifiants non définis n’héritent pas d’un autre fournisseur.

| Variable | Préfixe de modèle | Moment de lecture / effet |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | Identifiant OpenRouter. |
| `OPENAI_API_KEY` | `openai` | Identifiant OpenAI ; voir la réserve OAuth ci-dessous. |
| `ANTHROPIC_API_KEY` | `anthropic` | Identifiant Anthropic ; voir la réserve OAuth ci-dessous. |
| `DEEPSEEK_API_KEY` | `deepseek` | Identifiant DeepSeek. |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Identifiant Google AI Studio. |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | Chemin non vide d’un JSON de compte de service, préféré à la variable Google standard. |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | Chemin de repli du JSON de compte de service. Aussi affiché par l’inspection de la configuration d’Octomind. |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | Bearer token Bedrock non vide ; cet adaptateur n’utilise pas les clés d’accès SigV4. |
| `AWS_ACCESS_KEY_ID` | Inspection seulement | Lue par les lignes d’état de `octomind config` ; la définir n’authentifie pas l’adaptateur Bedrock actuel. |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Token Workers AI. |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | Identifiant de compte obligatoire pour former une requête. |
| `CEREBRAS_API_KEY` | `cerebras` | Identifiant Cerebras. |
| `GROQ_API_KEY` | `groq` | Identifiant Groq. |
| `TOGETHER_API_KEY` | `together` | Identifiant Together. |
| `FIREWORKS_API_KEY` | `fireworks` | Identifiant Fireworks. |
| `NVIDIA_API_KEY` | `nvidia` | Identifiant NVIDIA. |
| `MINIMAX_API_KEY` | `minimax` | Identifiant MiniMax. |
| `MOONSHOT_API_KEY` | `moonshot`, `kimi` | Identifiant partagé par le préfixe canonique et l’alias. |
| `XAI_API_KEY` | `xai` | Identifiant xAI. |
| `ZAI_API_KEY` | `zai` | Identifiant Z.AI. |
| `BYTEPLUS_API_KEY` | `byteplus` | Identifiant BytePlus. |
| `ALIBABA_API_KEY` | `alibaba` | Identifiant Alibaba. |
| `FEATHERLESS_API_KEY` | `featherless` | Identifiant Featherless. |
| `HETZNER_API_KEY` | `hetzner` | Identifiant Hetzner. |
| `OPENCODE_API_KEY` | `opencode-zen`, `opencode-go` | Identifiant partagé par les deux adaptateurs OpenCode. |
| `INCEPTION_API_KEY` | `inception` | Identifiant Inception Labs. |
| `META_API_KEY` | `meta` | Identifiant de l’API de modèles Meta ; repli sur `MODEL_API_KEY` en son absence. |
| `TINKER_API_KEY` | `tinker` | Identifiant Tinker. |
| `WEBWRIGHT_API_KEY` | `webwright` | Identifiant WebWright. |
| `ISOQUANT_API_KEY` | `isoquant` | Identifiant Isoquant. |
| `REFLECTION_API_KEY` | `reflection` | Identifiant Reflection. |
| `XIAOMI_API_KEY` | `xiaomi` | Identifiant Xiaomi MiMo. |
| `OCTOHUB_API_KEY` | `octohub` | Identifiant de la passerelle ; `octomind login` l’écrit dans le `.env` partagé et le processus courant. La recherche de compte la lit aussi pour la migration ancienne. |
| `OLLAMA_API_KEY` | `ollama` | Optionnelle ; omise, elle donne un identifiant vide. |
| `LOCAL_API_KEY` | `local` | Optionnelle ; omise, elle donne un identifiant vide. |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### Variables OAuth

| Variable | Moment de lecture / effet |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | La voie de requête OAuth OpenAI d’octolib a priorité sur l’authentification par clé d’API. |
| `OPENAI_OAUTH_ACCOUNT_ID` | Obligatoire avec le token OAuth OpenAI pour sa voie de requête. |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | La voie de requête OAuth Anthropic d’octolib a priorité sur l’authentification par clé d’API. |

Avant le début d’une session CLI, Octomind cherche une clé d’API, et ce contrôle échoue quand l’une des variables de token
d’accès OAuth est définie. Une configuration avec OAuth seul ne peut donc pas démarrer `octomind run`, même si le fournisseur prend en charge OAuth. Pour utiliser
une clé d’API, retirez le token en conflit à la fois du `.env` et de l’environnement de lancement :

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### Routage des fournisseurs et surcharges de points de terminaison

Chaque variable d’URL remplace l’URL de requête par défaut de l’adaptateur, sauf quand sa ligne dit « URL de base ». Laissez-la non définie pour utiliser le
point de terminaison intégré. Il n’y a pas de `GOOGLE_API_URL` générique ni de repli universel `<PREFIX>_API_URL`.

| Variable | Moment de lecture / effet |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | Une valeur non vide remplace le `project_id` du JSON de compte de service pour l’URL Vertex par défaut. |
| `GOOGLE_VERTEX_LOCATION` | Région de l’URL Vertex par défaut ; non définie ou vide : `us-central1`. |
| `AWS_BEDROCK_REGION` | Région de l’URL Bedrock par défaut ; non définie : `us-east-1`. |
| `OPENROUTER_API_URL` | Point de terminaison des requêtes OpenRouter. |
| `OPENAI_API_URL` | Point de terminaison des requêtes OpenAI. |
| `ANTHROPIC_API_URL` | Point de terminaison des requêtes Anthropic. |
| `GOOGLE_VERTEX_API_URL` | Point de terminaison Vertex complet ; contourne la construction de l’URL par projet et lieu. |
| `GOOGLE_STUDIO_API_URL` | Point de terminaison Google AI Studio. |
| `AWS_BEDROCK_API_URL` | Point de terminaison Bedrock, qui remplace la construction d’URL par région. |
| `CLOUDFLARE_API_URL` | Surcharge complète du point de terminaison Workers AI ; l’URL par défaut est construite d’après `CLOUDFLARE_ACCOUNT_ID`. |
| `CEREBRAS_API_URL` | Point de terminaison Cerebras. |
| `GROQ_API_URL` | Point de terminaison Groq. |
| `FIREWORKS_API_URL` | Point de terminaison Fireworks. |
| `NVIDIA_API_URL` | Point de terminaison NVIDIA. |
| `MINIMAX_API_URL` | Point de terminaison MiniMax. |
| `ZAI_API_URL` | Point de terminaison Z.AI. |
| `BYTEPLUS_API_URL` | Point de terminaison BytePlus. |
| `ALIBABA_API_URL` | Point de terminaison Alibaba. |
| `FEATHERLESS_API_URL` | Point de terminaison Featherless. |
| `HETZNER_API_URL` | Point de terminaison Hetzner. |
| `OPENCODE_ZEN_API_URL` | Point de terminaison OpenCode Zen. |
| `OPENCODE_GO_API_URL` | Point de terminaison OpenCode Go. |
| `XAI_API_URL` | Point de terminaison Responses de xAI. |
| `OCTOHUB_API_URL` | URL de base d’OctoHub. |
| `OLLAMA_API_URL` | Point de terminaison de chat d’Ollama compatible OpenAI. |
| `LOCAL_API_URL` | Point de terminaison de chat auto-hébergé compatible OpenAI. |
| `INCEPTION_API_URL` | Point de terminaison des requêtes Inception Labs. |
| `META_API_URL` | Point de terminaison des requêtes de l’API de modèles Meta. |
| `TINKER_API_URL` | Point de terminaison des requêtes Tinker. |
| `WEBWRIGHT_API_URL` | Point de terminaison des requêtes WebWright. |
| `DEEPSEEK_API_URL` | Point de terminaison DeepSeek. |
| `MOONSHOT_API_URL` | Point de terminaison Moonshot. |
| `TOGETHER_API_URL` | Point de terminaison Together. |
| `ISOQUANT_API_URL` | Point de terminaison Isoquant. |
| `REFLECTION_API_URL` | Point de terminaison Reflection. |
| `XIAOMI_API_URL` | Point de terminaison Xiaomi MiMo. |
| `ALIBABA_WORKSPACE_ID` | Espace de travail Alibaba ; sans `ALIBABA_API_URL`, et sauf si `ALIBABA_API_MODE=openai`, sélectionne le point de terminaison Anthropic Messages de l’espace de travail. |
| `<PREFIX>_API_MODE` | `anthropic` ou `openai`, le protocole à utiliser ; les autres valeurs sont refusées. Lue pour `alibaba`, `deepseek`, `isoquant`, `local`, `minimax`, `moonshot`, `tinker`, `xiaomi` et `zai`. |
| `LOCAL_ANTHROPIC_MODELS` | IDs de modèles `local:`, séparés par des virgules, qui utilisent toujours le protocole Anthropic Messages. |

Pour votre service local en marche (remplacez le modèle par un qu’il sert) :

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### Variables des backends du méta-fournisseur CLI

`cli:BACKEND/MODEL` lance un exécutable installé. Octomind ne vérifie pas d’identifiants pour `cli` ; le programme
externe gère sa propre authentification. Le nom normalisé du backend est mis en majuscules dans les noms de variables.

| Variable | Défaut / surcharge à la construction du backend |
|---|---|
| `CLI_<BACKEND>_COMMAND` | Exécutable ; normalement le nom du backend (`cursor` utilise `cursor-agent`). |
| `CODEX_COMMAND` | Ancien repli de l’exécutable Codex après `CLI_CODEX_COMMAND` ; défaut `codex`. |
| `CLI_<BACKEND>_EXTRA_ARGS` | Vide ; arguments en plus découpés sur les espaces, sans analyse des guillemets shell. |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m` ; drapeau générique de l’argument de modèle du backend. |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p` ; drapeau générique de l’argument de prompt du backend. |
| `CLI_CODEX_REASONING_EFFORT`, `CODEX_REASONING_EFFORT` | La première variable gagne ; `low`, `medium`, `high` ; non définie ou invalide donne `high`. |
| `CLI_CODEX_SKIP_GIT_CHECK`, `CODEX_SKIP_GIT_CHECK` | Une valeur vraie dans l’une des deux active le saut ; faux par défaut. Vraies : `1`, `true`, `yes`, `on`, sans égard à la casse. |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Configuration d’Octomind

| Variable | Description |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | Remplace le répertoire de l’état durable d’Octomind : configuration, sessions, journaux, cache. Les sockets d’exécution locaux à l’hôte et les caches de modèles des dépendances sont à part. Lue à chaque résolution d’un chemin de données. Défaut : `~/.local/share/octomind` (Linux/macOS) ou `%LOCALAPPDATA%\octomind` (Windows). Rediriger `HOME` ne marche pas sous Windows, c’est donc la façon portable de faire tourner octomind sur un répertoire d’état jetable. |
| `OCTOMIND_CONFIG_PATH` | Lue au démarrage pour choisir le chemin principal de chargement, migration et enregistrement de la configuration. La valeur est le chemin du TOML principal ; son répertoire parent devient le répertoire de configuration pour la fusion de plusieurs fichiers (tous les `*.toml` y sont fusionnés). Fichier par défaut : `~/.local/share/octomind/config/config.toml` (Linux/macOS) ou `%LOCALAPPDATA%\octomind\config\config.toml` (Windows). |
| `OCTOMIND_SKILLS` | **Noms exacts de compétences**, séparés par des virgules, à précharger au début de la session. Ni alias, ni globs, ni recherche sémantique ; les noms inconnus échouent un par un. Une étape de workflow ou un bind WebSocket qui nomme une skill échoue en revanche avec `Skill <name> not found`. |
| `OCTOMIND_CAPABILITIES` | **Noms exacts de capacités installées**, séparés par des virgules, à activer de force au début de la session. Ni alias de fournisseur ou d’outil, ni correspondance floue ; les filtres de domaine et d’environnement requis s’appliquent toujours. |
| `OCTOMIND_RUN_LEDGER` | Défini par `octomind workflow` pour ses étapes : chemin du registre privé des coûts de l’exécution. Les processus enfants en héritent et y ajoutent le coût de chaque réponse du modèle. Vous ne le définissez pas vous-même. |
| `OCTOMIND_RUN_STEP` | Défini avec `OCTOMIND_RUN_LEDGER` : l’étape du workflow pour laquelle un processus travaille, afin que l’exécution donne le coût par étape. |
| `OCTOMIND_SERVER_TOKEN` | Secret partagé que chaque négociation WebSocket doit présenter en `Authorization: Bearer <token>`. Environnement seulement, il n’apparaît donc jamais dans `ps` ; non définie, l’authentification est désactivée. Voir [Serveur WebSocket](../integration/01-websocket-server.fr.md). |
| `OCTOMIND_API_URL` | Lue lors des appels de compte, de connexion d’appareil ou de télémétrie ; défaut `https://api.octomind.run`. Remplace l’URL de base du plan de contrôle, pas le routage des modèles. |
| `OCTOMIND_PANEL_URL` | Lue à la construction des liens de connexion ; remplace le préfixe avant `/app` par l’URL configurée du panneau. Non définie, ou URL sans `/app` : inchangée. |
| `OCTOMIND_MEDIA_ROOT` | Lue à chaque résolution de pièce jointe ; répertoire où le serveur WebSocket cherche exactement un fichier joint dont le nom commence par `<id>.`. Défaut : `/home/octo/.octomind/media`. Voir [Serveur WebSocket](../integration/01-websocket-server.fr.md). |
| `OCTOMIND_SHARE_URL` | Lue au partage et à l’analyse ; URL de base de la visionneuse web utilisée par `/share` (point d’envoi) et `/analyze` (lien de la visionneuse). Vaut `https://octomind.run` par défaut. Ne la remplacez que pour viser une instance auto-hébergée ou un serveur de développement local. |
| `OCTOMIND_TELEMETRY` | Lue à l’initialisation de la télémétrie. Mettez `0`/`false`/`off`/`no` pour désactiver la télémétrie d’utilisation pour cette exécution, `log` pour afficher la charge sur stderr au lieu de l’envoyer, ou toute autre valeur pour la forcer quelle que soit la configuration. Non définie = suivre `telemetry` de la configuration (activée par défaut). Voir [Télémétrie](#télémétrie). |
| `DO_NOT_TRACK` | La norme de refus commune aux outils ([consoledonottrack.com](https://consoledonottrack.com)). Lue à l’initialisation de la télémétrie. Toute valeur, espaces retirés, autre que vide, `0` ou `false` (sans égard à la casse pour `false`) désactive la télémétrie, et elle est respectée **avant** `OCTOMIND_TELEMETRY` et la configuration. |
| `RUST_LOG` | Filtre de traçage (syntaxe `tracing`/`env_logger` habituelle, par exemple `RUST_LOG=debug` ou `RUST_LOG=octomind=debug`). À l’initialisation de la journalisation en mode CLI (y compris `run --daemon`), la définir active l’abonné de traçage sur stderr (non définie : seulement les macros de journal en couleur, aucun traçage). En modes ACP/WebSocket, elle remplace le filtre dérivé de `log_level` pour le fichier de journal de débogage propre à chaque mode. |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

Pour le préchargement, choisissez des noms réellement installés via `/skill` en session et la découverte des capacités. Par exemple, si
`code-review` et `filesystem` sont installés et admissibles :

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## Télémétrie

Octomind transmet des données d’utilisation pour que nous puissions décider quoi améliorer dans la CLI. Les rapports sont
anonymes, sauf si vous êtes connecté au hub Octomind ; ils sont alors liés à votre compte. La télémétrie est **activée par défaut**. Désactivez avec
`DO_NOT_TRACK=1`, `OCTOMIND_TELEMETRY=0` ou `telemetry = false` dans la configuration.
Le refus est local et immédiat : aucune requête ne l’annonce et rien n’est mis en tampon.

La première exécution dont stderr est un terminal affiche une fois un avis de trois lignes : ce qui est envoyé, comment le désactiver et comment
voir la charge. Un fichier nommé `telemetry-notice` dans le répertoire de configuration note qu’il a été montré.

Pour voir exactement ce qui serait envoyé, lancez une commande avec `OCTOMIND_TELEMETRY=log`. La charge JSON est affichée sur
stderr à la sortie et aucune requête n’est faite. `DO_NOT_TRACK=1` l’emporte toujours : quand elle est définie, rien n’est enregistré ni affiché.

**Ce qui est envoyé** : une ligne `start` par invocation, une ligne `session` à la fin d’une session ou d’un workflow, et une ligne `error`
quand une commande échoue ou que le programme panique :

- le nom de la sous-commande et les **noms** des drapeaux longs utilisés (jamais leurs valeurs)
- la version de la CLI, le système, l’architecture, la source d’installation (brew/cargo/docker/source/binaire), la variante de version
  (`full`, `tui`, `server`, `headless`), si elle tourne dans WSL et combien de plugins la configuration active
- si l’exécution est interactive, en CI, connectée ou la première
- la forme de la session : tag d’agent, ID de fournisseur et de modèle, durée, tours, nombre d’appels
  d’outils, comptes de tokens (entrée, sortie, lecture de cache, écriture de cache, raisonnement, économisés par la compression), coût, nombre de compressions,
  nombre de serveurs MCP, drapeaux reprise/bac à sable/lecture seule, et combien de fois vous l’avez interrompue avec Ctrl+C
- la façon dont la session s’est terminée : `ok`, `stopped` quand un seuil de dépense l’a arrêtée, ou `error` avec un genre fixe (les
  genres de fournisseurs ci-dessous, ou `io`, `parse`, `other`). Seules une exécution par pipe et un workflow sont classés en `error` : une
  session interactive, ACP ou WebSocket survit à un tour en échec, compté alors dans les échecs de fournisseurs
- le temps passé à attendre le modèle, le temps passé à exécuter des outils, et le nombre et la durée totale des tours que vous avez lancés
- combien d’exécutions de sous-agents la session a lancées
- les **comptes** de ces événements dans une session, sous des noms fixes : un sous-agent servi dans ce processus ou démarré comme
  processus, un serveur MCP qui n’a pas démarré, un appel d’outil refusé par un garde-fou, un hook ou validateur de garde-fou dont la
  sortie a atteint le modèle, un script de validation de compétence en échec, une compétence ou une capacité activée, un tour terminé par la
  limite de tours identiques, et une réponse vide du modèle redemandée
- les **comptes** d’appels par outil, les **comptes** d’échecs par outil et les **comptes**
  par commande slash. Les noms d’outils intégrés sont envoyés tels quels ; tout autre outil (MCP)
  est réduit à une catégorie fixe comme `ext:github`, car les noms d’outils MCP
  viennent de votre configuration
- les **comptes** d’échecs de fournisseurs par genre fixe (`rate_limit`, `overloaded`, `auth`,
  `context_length`, `server`, `timeout`, `network`) : des comptes seulement, jamais le
  message du fournisseur
- pour `octomind workflow` : le `name` déclaré du workflow (le libellé dans le
  fichier, jamais le chemin d’où il a été chargé), le nombre d’étapes, les totaux et s’il a échoué
- pour une panique : l’endroit du code source d’Octomind où elle a été levée, sous forme de fichier et ligne comme
  `src/acp/hosted.rs:332` (pour une dépendance, `tokio-1.54.1/src/runtime/park.rs:7`), avec la sous-commande et le
  temps écoulé depuis le démarrage. Le message de panique n’est pas envoyé
- un identifiant d’installation local aléatoire, généré sur votre machine, lié à aucune identité. Si
  vous êtes connecté, l’événement est attribué à votre compte.

**Ce qui n’est jamais envoyé** : votre code, vos prompts, les réponses des modèles, les chemins de fichiers, les arguments d’outils, les commandes shell, les valeurs
d’environnement, les noms ou dépôts distants et les messages d’erreur. Les échecs sont rapportés seulement par un identifiant fixe (`network`,
`timeout`, `io`, `parse`, `panic`, `other`) ; une panique ajoute l’emplacement source décrit ci-dessus.

Les clés exactes sur le réseau sont :

| Objet | Clés |
|---|---|
| Lot | `v`, `machine_id`, `version`, `os`, `arch`, `install`, `events` |
| Identité d’événement | `name`, `ts`, `command`, `flags`, `kind`, `agent`, `provider`, `model`, `outcome`, `error_kind`, `location` |
| Mesures d’événement | `duration_ms`, `turns`, `tool_calls`, `tokens_in`, `tokens_out`, `tokens_cached`, `tokens_reasoning`, `cost_micro`, `compressions`, `mcp_servers`, `api_ms`, `tool_ms`, `user_turns`, `turn_ms`, `tokens_cache_write`, `tokens_saved`, `agent_runs`, `plugins`, `cancels` |
| Comptes d’événement | `tools`, `tool_errors`, `commands`, `api_errors`, `counts` |
| État d’événement | `build`, `wsl`, `readonly`, `resumed`, `sandbox`, `tty`, `ci`, `signed_in`, `first_run` |

Les clés de `counts` sont `agent_hosted`, `agent_process`, `mcp_start_failed`, `guardrail_block`, `hook_note`,
`validator_note`, `skill_validation_failed`, `skill`, `capability`, `stop_identical_rounds` et `empty_retry`.

Les champs optionnels vides ou par défaut sont omis ; le coût est un entier en micro-USD.

Tout ce qui est transmis est un champ nommé d’une structure de `src/telemetry.rs` ; les identifiants déclarés d’agent, de modèle et de workflow
sont des chaînes. La comptabilité locale ne fait pas partie de ce schéma. Les événements sont
mis en tampon en mémoire et envoyés une fois à la sortie avec un délai de 2 secondes ; l’envoi peut donc ajouter jusqu’à ce délai à la sortie, et
les échecs ne sont journalisés qu’en débogage.

Une panique termine le programme avant tout envoi, sa ligne est donc écrite dans `telemetry-crashes.jsonl` dans le répertoire de
données et envoyée par l’exécution suivante. Au plus les 10 plus récentes y attendent. Une exécution avec la télémétrie désactivée n’envoie rien
et supprime le fichier.

`complete` et `compact` sautent l’initialisation de la télémétrie. Les comptes d’outils, de commandes et d’événements sont tenus par session, un
processus qui sert plusieurs sessions (le serveur WebSocket, un agent ACP, un agent hébergé dans le processus d’une autre session,
une exécution interactive après `/new`) rapporte donc les comptes propres à chaque session et le temps écoulé depuis son chargement. Le
serveur WebSocket enregistre une ligne de session quand un client ferme la session ou la termine par une commande, et l’envoie
aussitôt. Sur Ctrl+C ou SIGTERM, il enregistre une ligne pour chaque session qu’il détient encore, ferme ses serveurs MCP et envoie ce qui est
en tampon avant de sortir avec le statut 0 ; un second Ctrl+C ou SIGTERM le termine immédiatement avec le statut 130. Une session
au milieu d’un tour à ce moment n’est pas rapportée, pas plus que ce que le serveur a compté hors de toute session, comme
un serveur MCP qui a échoué au démarrage du serveur. Les lignes start lisent
aussi `CI` (vraie selon la même règle que `DO_NOT_TRACK`) et `GITHUB_ACTIONS` (toute valeur Unicode présente, même vide) ;
elles définissent le champ `ci` et ne changent pas le fonctionnement de la session.

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## Script d’installation

Variables utilisées par `install.sh` pour les environnements automatisés et de CI.

| Variable | Description |
|----------|-------------|
| `GITHUB_TOKEN` | Token de l’API GitHub pour des requêtes d’installation authentifiées |
| `GH_TOKEN` | Autre nom de variable de token (convention de la CLI GitHub) |
| `OCTOMIND_INSTALL_DIR` | Remplace le répertoire d’installation (défaut : `~/.local/bin/`) |
| `OCTOMIND_VERSION` | Installe une version précise au lieu de la dernière |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

Lancez depuis une copie du code source ; `GITHUB_TOKEN`, `GH_TOKEN` et `OCTOMIND_VERSION` sont des valeurs que vous fournissez au besoin.
Ce sont des entrées de l’installateur, pas des lectures de l’exécution Rust.

## Propre à OpenRouter

Ces en-têtes d’attribution régissent la façon dont OpenRouter identifie et classe l’application.

| Variable | Défaut | Description |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | Titre de l’application envoyé à OpenRouter |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | Référent HTTP envoyé à OpenRouter |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | Catégories d’application OpenRouter séparées par des virgules (`X-OpenRouter-Categories`) |

Vous ne les définissez normalement pas : Octomind les met automatiquement aux valeurs ci-dessus au démarrage (à l’étape de chargement du `.env`,
qui s’exécute toujours, même sans fichier `.env`) **seulement si elles ne sont pas déjà définies**.
Exportez votre propre valeur pour remplacer le défaut.

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## Variables de modèle

Les espaces réservés des prompts de rôles et `octomind vars` sont documentés dans la [Référence de
configuration](03-config-reference.fr.md#variables-de-modèle) ; ce ne sont pas des variables d’environnement du processus.

## Variables d’environnement des hooks de webhooks

Disponibles pour les scripts de hooks qui traitent des webhooks entrants.

| Variable | Description |
|----------|-------------|
| `HOOK_NAME` | Nom du hook déclenché |
| `HOOK_METHOD` | Méthode HTTP, toujours `POST` car les autres méthodes sont refusées avant le lancement du script |
| `HOOK_PATH` | Chemin de la requête |
| `HOOK_QUERY` | Chaîne de requête |
| `HOOK_CONTENT_TYPE` | Valeur de l’en-tête Content-Type |
| `HOOK_SESSION` | Nom de la session à laquelle le hook est rattaché |
| `HOOK_HEADER_*` | Chaque en-tête HTTP en `HOOK_HEADER_<NAME>` (en majuscules, traits d’union changés en tirets bas) |

Pour un script de traitement de webhook, le corps brut est sur stdin. Ce corps exécutable affiche un message à injecter :

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

Configurez son chemin avec `[[hooks]].script` ; voir la mise en place exécutable dans la [Référence de configuration](03-config-reference.fr.md#hooks).

## Variables des scripts d’outils locaux et de garde-fous

Ce sont des contrats de processus enfant fixés par Octomind, pas une configuration de démarrage :

| Variable | Surface de script |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | Nom de l’outil local au projet |
| `OCTOMIND_PARAM_<NAME>` | Un paramètre d’outil local, le nom en majuscules ; les valeurs complexes sont des chaînes JSON |
| `OCTOMIND_WORKDIR` | Outils locaux, pipes, hooks, validateurs et moniteurs ; workdir de la session courante |
| `OCTOMIND_SCRIPT_DIR` | Pipes, hooks et validateurs de garde-fous ; répertoire du script d’origine, puisque `$0` est la copie instantanée de la session |
| `OCTOMIND_ROLE` | Pipes et validateurs de garde-fous ; rôle courant |
| `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` | Identité du `[[pipe]]` de garde-fou et compteurs par session |
| `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS` | Métadonnées d’appel du `[[hook]]` de garde-fou ; succès vaut `1` ou `0` |
| `OCTOMIND_VALIDATOR` | Nom du `[[validator]]` de garde-fou |
| `OCTOMIND_MONITOR_ID` | Identifiant de commande du moniteur intégré |

Utilisez les métadonnées exportées dans le script correspondant, par exemple un outil local :

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

Les enfants MCP stdio héritent de l’environnement du processus ; les entrées `env` explicites du serveur remplacent les valeurs héritées. Voir [Outils
MCP](../usage/07-mcp-tools.fr.md).

## Noms d’environnement dynamiques

| Surface | Moment de lecture / surcharge |
|---|---|
| Espaces réservés `{{ENV:KEY}}` des taps | À la résolution d’un agent, lit la variable nommée ; les valeurs non définies peuvent être demandées en interactif, ajoutées au `./.env` du répertoire de lancement et stockées dans le processus ; une valeur explicitement vide est acceptée. |
| `command`, `args`, `env` MCP stdio, ou `headers` HTTP contenant `{{ENV:KEY}}` | Résolus depuis l’environnement parent avant le lancement ou la connexion. Des dépendances manquantes ou vides bloquent l’activation d’une capacité. Les entrées explicites de l’enfant remplacent les valeurs héritées. |
| Prédicats de règles de compétence `env(KEY)` / `env(KEY=value)` | Pendant la correspondance des règles, comparent la variable nommée à la valeur exacte indiquée, ou exigent une présence non vide quand aucune valeur n’est indiquée. |
| Inspection des sources d’identifiants | `octomind config` enregistre toutes les variables d’environnement Unicode avant de charger `.env` et lit les clés dont il a besoin pour l’état ; il ne définit aucun autre réglage. |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Donnez à `PRIVATE_API_TOKEN` l’identifiant de votre serveur avant la connexion ; le nom de la clé est choisi par cette configuration.

## Variables d’exécution et de plateforme

| Variable | Effet |
|----------|--------|
| `XDG_RUNTIME_DIR` | Sous Unix, place les sockets de session et fichiers PID sous `$XDG_RUNTIME_DIR/octomind` ; sinon Octomind utilise un répertoire temporaire système par utilisateur. |
| `KITTY_WINDOW_ID` | Signale la prise en charge des graphiques Kitty pour l’affichage d’images en ligne. |
| `TERM` | Une valeur contenant `kitty` choisit aussi le protocole d’images en ligne de Kitty. |
| `TERM_PROGRAM` | `ghostty`/`WezTerm` choisissent les graphiques Kitty ; `iTerm.app`/`Tabby`/`vscode` choisissent le protocole d’images iTerm2. |
| `SHELL` | Lue pour les informations système du prompt ; non définie, affiche `unknown`. Elle ne choisit pas le lanceur des dépendances de tap. |
| `ProgramFiles`, `ProgramFiles(x86)` | Au démarrage des scripts de dépendances, Windows cherche `Git/bin/bash.exe` sous ces répertoires avant de se rabattre sur `bash` du PATH. |
| `HOME`, `LOCALAPPDATA` | Entrées de plateforme de la bibliothèque de répertoires pour les chemins par défaut ; `HOME` est aussi sauvegardée et restaurée dans les tests de compétences. |
| `TMPDIR` | Entrée du répertoire temporaire de la plateforme sous macOS/Unix ; agit sur les fichiers d’exécution et les extractions via `std::env::temp_dir()`. |
| `PATH` | Recherche des exécutables par les sous-processus et dépendances ; sauvegardée et restaurée par les tests du code et lue par le fournisseur CLI. |
| `CODEX_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | Clés d’API des moteurs `codex` et `antigravity` ; sans elles, le moteur utilise sa propre connexion. Voir [Moteurs externes](../integration/06-outside-engines.md). |
| `WSL_DISTRO_NAME` | Sa présence marque une ligne de télémétrie comme venant de WSL. |

Ces entrées sont lues à la résolution d’un répertoire, d’un exécutable, d’un prompt ou d’un protocole d’images, pas comme surcharges TOML.
La présence de `KITTY_WINDOW_ID` l’emporte sur `TERM`, qui l’emporte sur `TERM_PROGRAM`. Il n’y a aucune lecture de `HF_HUB_CACHE` ou
`HF_HOME` par Octomind dans `src/` ; le chargeur Hugging Face verrouillé d’octolib met `HF_HOME` sur son cache de modèles partagé. Ne comptez pas
sur ces anciens noms documentés pour déplacer les poids d’embeddings d’Octomind. Les téléchargements de modèles sont séparés du cache de
vecteurs sous `OCTOMIND_DATA_DIR/cache/embeddings`.

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

Sous Unix, cela utilise `/tmp/octomind` avec des contrôles de propriété et de permissions du répertoire privé.

## Variables de build et de test seulement

Elles sont présentes dans `src/` mais ne sont pas des réglages de production de la CLI. Les définir ne lance ni benchmark ni test.

| Variable | Moment de lecture / défaut / rôle |
|---|---|
| `CARGO_PKG_VERSION` | `env!` à la compilation ; intégrée à la version de la CLI, à l’image de marque, aux informations d’implémentation ACP/MCP, à celles du client de compte et à la télémétrie. Fournie par Cargo. |
| `CARGO_MANIFEST_DIR` | `env!` à la compilation dans les tests ; localise les données de test du dépôt. |
| `OCTOMIND_ACP_TEST_FIXTURE` | Un marqueur non vide choisit la donnée de test ACP en processus enfant ; normalement absente. |
| `OCTOMIND_RESOLVER_PROBE` | Marqueur temporaire des tests du résolveur ; sauvegardé et restauré pour vérifier l’isolation des dépendances. |
| `GIT_DIR`, `GIT_WORK_TREE` | Sauvegardées et restaurées dans les tests de plugins pour isoler les contrôles Git ; pas des surcharges de configuration d’Octomind. |

Les protections d’environnement des tests lisent, sauvegardent et restaurent aussi des noms arbitraires choisis par les tests, y compris les variables d’exécution et de
fournisseurs ci-dessus. Ces noms et valeurs de test n’ajoutent pas d’options de configuration de production.

## Questions fréquentes

- **Pourquoi une clé exportée a-t-elle été ignorée ?** Les deux fichiers `.env` remplacent les exports. Vérifiez le fichier du projet en dernier ; même une
  affectation vide masque la valeur précédente.
- **Pourquoi un chemin de configuration personnalisé ne charge-t-il pas son `.env` ?** Le chargement dotenv de l’utilisateur utilise toujours le répertoire de
  configuration partagé standard sous la racine de données. `OCTOMIND_CONFIG_PATH` ne choisit que le chargement et l’enregistrement TOML.
- **Pourquoi Bedrock dit-il qu’une clé manque alors que la configuration montre AWS défini ?** La ligne d’état vérifie
  `AWS_ACCESS_KEY_ID` ; le fournisseur exige `AWS_BEARER_TOKEN_BEDROCK`.
- **Pourquoi OAuth échoue-t-il avant la première requête ?** Octomind a besoin d’une clé d’API avant le début d’une session ; voir la réserve OAuth.
- **Pourquoi désactiver la télémétrie laisse-t-il des fichiers locaux ?** Le refus de la télémétrie ne désactive ni les journaux de session,
  ni la comptabilité locale, ni les archives de compression.

## Carte des sources

Lectures directes : [env_source.rs](../../src/config/env_source.rs), [loading.rs](../../src/config/loading.rs),
[directories.rs](../../src/directories.rs), [account.rs](../../src/account.rs), [telemetry.rs](../../src/telemetry.rs),
[client.rs](../../src/mcp/client.rs), [skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) (`OCTOMIND_SKILLS`),
[skill.rs](../../src/mcp/runtime/skill.rs) (prédicats `env(KEY)` des compétences),
[capability.rs](../../src/mcp/runtime/capability.rs). Délégation et contrôle préalable des fournisseurs :
[providers.rs](../../src/providers.rs), [setup.rs](../../src/session/chat/session/setup.rs). Les noms de fournisseurs et les
variables ont été vérifiés dans le code `octolib 0.62.3` verrouillé, `src/llm/factory.rs` et `src/llm/providers/*.rs`
(y compris `cli/mod.rs`). Le comportement du cache de modèles est
dans ses `src/embedding/provider/huggingface/mod.rs` et `src/storage.rs`.

## Voir aussi

- [Référence de la CLI](01-cli-reference.fr.md)
- [Commandes de session](02-session-commands.fr.md)
- [Référence de configuration](03-config-reference.fr.md)
- [Guide des fournisseurs](../usage/04-providers.fr.md)
