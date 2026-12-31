# Fournisseurs d’IA : routage multi-LLM et modèles locaux

Choisissez et authentifiez des modèles avec `provider:model` : hub Octomind, fournisseurs directs, points d’accès locaux et modèles via CLI.

## Commencer avec OctoHub

La configuration livrée utilise par défaut le hub Octomind (les modèles `octohub:`). La mise en place la plus courte consiste à lancer `octomind` dans un terminal
et à choisir le hub sur l’écran de premier lancement, ou à se connecter directement :

```bash
octomind login
octomind
```

`octomind login` lance un flux d’autorisation d’appareil, affiche un code court et ouvre une page d’approbation dans le navigateur. Après
approbation, Octomind stocke `OCTOHUB_API_KEY` dans `<data-dir>/config/.env` et la session du compte dans
`<data-dir>/config/auth.json`. Vous n’avez pas besoin d’identifiants séparés pour les modèles utilisés via le hub.

Le modèle par défaut est `octohub:auto`. Pour utiliser un autre modèle proposé par le hub pour une session, passez une
surcharge de modèle explicite :

```bash
octomind run -m 'octohub:<model>'
```

Remplacez `<model>` par un nom de modèle proposé par le hub. Octomind envoie tout nom non vide, et le hub décide si votre
clé peut utiliser ce modèle.

Pour utiliser un autre déploiement de la passerelle OctoHub, définissez `OCTOHUB_API_URL` sur son URL de base et `OCTOHUB_API_KEY` sur
l’identifiant émis par ce déploiement. Par exemple, si votre passerelle écoute en local sur le port 8080 :

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### Routage par usage avec `octohub:auto`

Octomind indique à quoi sert chaque requête dans l’en-tête `X-Model-Purpose`, pour qu’une passerelle puisse choisir un modèle pour
`octohub:auto` selon l’usage. Il envoie l’une de deux valeurs :

| Usage | Profil Octomind |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

La configuration livrée utilise `octohub:auto` pour les deux. Ce sont des modifications de profils existants, pas une configuration de
remplacement complète ; conservez leurs autres champs :

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

L’en-tête réserve aussi la valeur `supervisor`, qu’Octomind n’envoie plus : le plugin Besydr fait désormais ce travail,
avec ses propres requêtes et réglages. La passerelle contrôle le routage et la disponibilité des modèles ; Octomind n’implémente
pas sa politique de routage.

## Apporter vos propres clés

Vous pouvez vous passer du hub. Le chemin le plus court est la configuration interactive :

```bash
octomind configure
```

Choisissez votre fournisseur, saisissez la clé quand elle est demandée (saisie masquée) et choisissez le modèle principal. La configuration demande ensuite si la
compression doit utiliser le même modèle ; répondez `n` pour en choisir un moins cher. La clé est enregistrée dans le
`<data-dir>/config/.env` utilisateur (permissions réservées au propriétaire sous Unix), jamais dans `config.toml`. Le même écran
apparaît au premier lancement interactif d’`octomind` quand aucune configuration n’existe encore.

Besydr, le programme qui vérifie le travail de l’agent, utilise deux modèles à lui, `octohub:auto` par défaut, qui ont besoin du hub. Quand Besydr est installé, la configuration demande donc `Set up Besydr's models now? [y/N]` après le choix de votre fournisseur ; `y` ouvre `besydr configure`.

Pour le faire à la main, exportez votre identifiant. Par exemple, pour OpenAI :

```bash
export OPENAI_API_KEY="your_key"
```

Remplacez `your_key` par votre identifiant. Dans la configuration générée, changez `name` dans les deux profils existants en
gardant leurs autres réglages. Une seule surcharge du modèle principal laisse le profil de compression livré sur le hub Octomind :

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

Puis validez et démarrez une session :

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

Utilisez un modèle auquel votre compte fournisseur a accès. Un modèle de rôle explicite peut remplacer le modèle principal par défaut ; consultez
[Rôles](06-roles.fr.md) si un autre modèle apparaît.

### Priorité des fichiers d’environnement

Les clients de fournisseurs lisent les identifiants dans l’environnement. `octomind config --api-key` refuse d’enregistrer une clé ; placez
les identifiants dans l’environnement ou un fichier `.env`, ou laissez `octomind configure` écrire le `.env` utilisateur pour vous.

Octomind charge les identifiants depuis trois sources, les suivantes remplaçant les précédentes :

1. Environnement du processus
2. `<data-dir>/config/.env` utilisateur
3. `./.env` local au projet

Un `.env` de projet peut sélectionner d’autres identifiants que le fichier utilisateur. Par exemple, placez cette ligne dans `.env`, avec votre
vraie clé, et gardez le fichier hors du gestionnaire de versions :

```bash
OPENAI_API_KEY="your_key"
```

Retirez les affectations périmées des fichiers suivants si vous voulez qu’une valeur exportée s’applique. Le traitement des valeurs vides varie selon le
fournisseur ; n’utilisez pas une affectation vide comme repli d’identifiant. `OCTOMIND_CONFIG_PATH` ne change pas le répertoire
d’identifiants utilisateur.

## URL des points d’accès locaux

Dans `octomind configure`, choisissez `local` pour tout serveur de modèles sur cet ordinateur. La ligne `ollama` désigne Ollama Cloud.

`local:` pointe par défaut sur `http://localhost:11434/v1/chat/completions`. `ollama:` pointe par défaut sur
`https://ollama.com/v1/chat/completions`, définissez donc un point d’accès explicite pour utiliser un serveur Ollama local :

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

Cela exige que ce modèle soit disponible sur votre serveur en marche. Configurez aussi la compression si toutes les requêtes
aux modèles doivent rester locales ; un plugin comme Besydr a ses propres réglages de modèle. Utilisez le chemin complet du point d’accès pour `LOCAL_API_URL` et `OLLAMA_API_URL` ; `OCTOHUB_API_URL` prend
une URL de base. L’adaptateur `openai:` utilise l’API Responses ; utilisez `local:` pour un point d’accès local compatible Chat Completions.

## Modèles locaux adossés à une CLI

Le méta-fournisseur spécial `cli` exécute une CLI d’agent locale et saute la validation des identifiants de fournisseur. Son format est
`cli:<backend>/<model>` :

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

Choisissez un modèle accepté par votre backend installé, et modifiez la table `[model]` existante. Le backend
doit être installé et authentifié séparément. Les adaptateurs connus sont `codex`, `claude`, `cursor` et `gemini` ; les autres
noms de backend utilisent l’adaptateur générique. L’exécutable porte par défaut le nom du backend, sauf Cursor qui utilise
`cursor-agent`.

| Motif de variable | Effet |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | Nom ou chemin de l’exécutable ; le nom du backend est en majuscules dans la variable |
| `CLI_<BACKEND>_EXTRA_ARGS` | Arguments supplémentaires découpés aux espaces, sans analyse des guillemets du shell |
| `CLI_<BACKEND>_MODEL_FLAG` | Remplace l’option de modèle de l’adaptateur |
| `CLI_<BACKEND>_PROMPT_FLAG` | Remplace l’option de prompt de l’adaptateur |

Le backend Codex accepte aussi ces variables de compatibilité :

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` et `CLI_CODEX_REASONING_EFFORT` ont priorité sur leurs alias `CODEX_`. La compression
a toujours besoin de son propre fournisseur fonctionnel.

## Changer de modèle

Surchargez seulement l’invocation en cours :

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

Changez la session active :

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

Ou modifiez `[model].name` pour la valeur par défaut persistante. Les profils de rôle et de compression peuvent remplacer le profil
principal, comme décrit dans [Configuration](03-configuration.fr.md#profils-de-modèles-et-usages).

## Diagnostiquer la mise en place du fournisseur

Examinez les réglages chargés et faites une petite requête au fournisseur :

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` signale la connexion Octomind à part d’une clé de passerelle exportée à la main. Ses lignes d’identifiants sont
incomplètes et incluent d’anciens noms de variables Google/AWS ; utilisez la référence des fournisseurs ci-dessous pour les entrées réelles. La validation
de la configuration vérifie la configuration et les noms de modèles, pas l’authentification distante ni l’accès du compte.

Échecs courants :

- `Invalid model format` : indiquez les deux parties de `provider:model`.
- `Unsupported provider` : utilisez un préfixe de la référence des fournisseurs ci-dessous.
- Identifiants manquants : définissez les variables du préfixe choisi, ou lancez `octomind login` pour le hub Octomind par défaut.
- Le hub Octomind refuse votre clé : forcez une nouvelle connexion pour remplacer l’identifiant stocké sur la machine :

```bash
octomind login --force
```

## Référence des fournisseurs

Le tableau reflète `octolib` 0.62.3, figé dans `Cargo.lock`. Les variables de point d’accès sont des surcharges optionnelles.

| Fournisseur | Préfixe | Variables d’identifiants et de routage | Surcharge du point d’accès |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | Connexion avec `octomind login chatgpt` ; utilise votre forfait ChatGPT | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` ou `GOOGLE_APPLICATION_CREDENTIALS` ; `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` optionnelles | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK` ; `AWS_BEDROCK_REGION` optionnelle | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` et `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` ou `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY` ; `ALIBABA_WORKSPACE_ID` optionnelle | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`, avec repli sur `MODEL_API_KEY` en son absence | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | `OCTOHUB_API_KEY` si nécessaire | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` est optionnelle | `OLLAMA_API_URL` |
| Point d’accès local compatible OpenAI | `local` | `LOCAL_API_KEY` est optionnelle | `LOCAL_API_URL` |

L’ancien préfixe `google:` n’est pas accepté par la fabrique de fournisseurs actuelle ; utilisez `google-vertex:` ou
`google-studio:`. Le préfixe `kimi:` est un alias de `moonshot:` et utilise `MOONSHOT_API_KEY`.

Pour un autre préfixe, suivez la même procédure d’export et de profil avec la variable et le modèle correspondants.
L’attribution OpenRouter vaut par défaut `Octomind` et `https://octomind.run` seulement quand les variables sont absentes :

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## Voir aussi

- [Configuration](03-configuration.fr.md) — profils de modèles et priorités
- [Variables d’environnement](../reference/04-environment-variables.fr.md) — référence plus large des variables d’exécution
- [Compression](08-compression.fr.md) — comportement du profil de compression
