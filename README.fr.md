<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind — harnais open source pour agents de code" />
  </a>

  <h3>Un agent de code open source pour votre terminal. Utilisez-le avec le modèle de votre choix.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Site web](https://octomind.run) · [Documentation](https://octomind.run/docs/) · [Registre de taps](https://github.com/muvon/octomind-tap) · [Benchmarks](#benchmarks) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind lit et modifie votre code, exécute des commandes et cherche dans votre dépôt. Il fonctionne avec OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama et d’autres fournisseurs. Il ne vous demande pas d’approuver chaque appel d’outil : vous écrivez dans un fichier des [règles](#garde-fous-en-code) sur ce qu’il ne doit pas faire, de sorte que le même agent peut tourner en CI sans que personne ne surveille. Par défaut, ce fichier n’existe pas et l’agent peut utiliser tous les outils que son rôle autorise.

Installez-le sur macOS (Apple Silicon) ou Linux, puis lancez-le dans votre projet. Au premier lancement, il demande quel fournisseur de modèles utiliser. [Windows, Homebrew et autres options](#installation).

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

Avec le même modèle que Codex CLI, Octomind a utilisé environ un tiers de tokens en moins par tâche résolue sur gpt-6.1-sol, et moitié moins sur gpt-6.2-astra. Face à [Freehand](https://github.com/microsoft/FreeHand), l’agent à un seul outil de Microsoft, sur gpt-6.3-astra, il a résolu autant de tâches isolées avec à peu près le même nombre de tokens par résolution :

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind face à Codex CLI, Freehand et Pi avec le même modèle, suite GOLD d’octobench, 5 tours par client. gpt-6.1-sol : les deux ont résolu 38 exécutions isolées sur 65, tokens par résolution 3,4 M pour Codex CLI et 2,2 M pour Octomind, coût par résolution 0,59 $ et 0,45 $. gpt-6.2-astra : 56 résolues sur 65 pour Codex CLI et 53 sur 65 pour Octomind, tokens par résolution 3,0 M et 1,5 M, coût par résolution 1,85 $ et 1,15 $. gpt-6.3-astra : 54 résolues sur 65 pour Freehand comme pour Octomind, tokens par résolution 1,7 M pour les deux, coût par résolution 1,45 $ pour Freehand et 1,37 $ pour Octomind. Paire distincte sur gpt-6.3-astra : 56 résolues sur 65 pour Pi et 53 sur 65 pour Codex CLI, tokens par résolution 3,1 M et 2,9 M, coût par résolution 1,88 $ et 1,81 $">
    </picture>
  </a>
</p>

Les taux de résolution des tâches isolées étaient égaux sur gpt-6.1-sol et, face à Freehand, sur gpt-6.3-astra, et ne montraient pas de différence nette sur gpt-6.2-astra (56 sur 65 pour Codex CLI, 53 sur 65 pour Octomind). Pi et Codex CLI ont été exécutés sur gpt-6.3-astra comme une paire distincte et en ont résolu 56 et 53 sur 65. [Chiffres et relevés par tour](#octomind-face-à-codex-cli-freehand-et-pi-avec-le-même-modèle).

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind corrige le bug des plages imbriquées, réussit les sept tests et laisse le fichier de test inchangé">
  </a>
</p>

La [démo enregistrée d’une correction de bug](examples/fix-a-bug) : deux tests en échec, une correction par l’agent et une nouvelle exécution indépendante des tests.

Octomind est open source sous Apache 2.0. L’installation par défaut télécharge aussi [Besydr](#besydr), un plugin gratuit à code source fermé qui planifie le travail, le vérifie et en tire des leçons. Une ligne de configuration le désactive.

## Comment ça marche

Le schéma suit un tour, de votre message à la réponse : ce que le modèle voit, comment il exécute des outils, quand le tour peut se terminer et ce dont la session suivante se souvient. Octomind, à gauche, exécute la boucle. [Besydr](https://besydr.com), à droite, est sollicité à cinq endroits de celle-ci.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Deux couloirs. Octomind (open source) exécute la boucle de l’agent : prompt, assemblage du contexte (AGENTS.md et compétences, compression), modèle, boucle d’outils (guards, outils MCP, hooks, arrêt en cas de répétition), fin du tour, validateurs, réponse. Besydr (code source fermé, gratuit avec Octomind, besydr.com) répond à cinq événements de cette boucle : à chaque prompt, il ajoute les leçons pertinentes et les règles permanentes ; avant les outils, il peut refuser un appel ; après les outils, il condense les gros résultats et ajoute des remarques sur la boucle ; quand le modèle dit avoir terminé, il lance la vérification d’achèvement ; et à /done ou à la sortie, il retient des leçons que les sessions suivantes rappellent">
</picture>

- **Ce que voit le modèle** est construit une fois par message de l’utilisateur, et non à chaque tour d’outils : `AGENTS.md`, les compétences dont les règles correspondent au prompt (dossiers `SKILL.md` standard) et les lots d’outils dont ces compétences ont besoin (ils démarrent leurs propres serveurs MCP à la demande). Besydr ajoute les quelques leçons passées qui correspondent et vos règles permanentes. [Compétences](doc/usage/15-skills.fr.md) · [Apprentissage](doc/usage/13-learning.fr.md)
- **La compression** remplace les anciens tours par un résumé quand la conversation devient longue. Les messages d’origine restent dans l’archive de la session, et le résumé indique de quel bloc de l’archive vient chaque partie. L’agent peut récupérer n’importe quel bloc mot pour mot avec l’outil `recall`. Le bloc arrive comme un résultat d’outil normal, les messages précédents ne changent donc pas et le cache de prompt reste valide. [Compression](doc/usage/08-compression.fr.md)
- **Les guards, hooks et validateurs** sont des règles de `.agents/guardrails.toml` et les scripts qu’elles appellent. Aucun modèle ne décide s’ils s’appliquent, et ils s’exécutent avant les contrôles de Besydr. [Garde-fous](doc/usage/18-guardrails.fr.md)
- **Les tours d’outils répétés** mettent fin au tour avec un avis dès que `max_identical_rounds` (10 par défaut) tours identiques se sont enchaînés. Octomind le fait lui-même, avec ou sans Besydr.

### Besydr

[Besydr](https://besydr.com) planifie le travail, le vérifie et en tire des leçons. C’est un programme séparé à code source fermé, gratuit avec Octomind pour l’instant. Octomind lui-même est open source (Apache 2.0) et exécute la boucle de l’agent, les outils et les garde-fous.

Octomind exécute Besydr comme un plugin. À des points fixes de la boucle, Octomind lui envoie un événement, attend la réponse et l’applique :

| Quand | Ce que fait Besydr |
|---|---|
| À chaque prompt | Ajoute à ce que voit le modèle les quelques leçons passées qui correspondent et vos règles permanentes |
| Avant les appels d’outils | Vérifie la série d’appels et n’en refuse un que lorsqu’il confirme un conflit |
| Après les appels d’outils | Réduit un résultat trop volumineux aux lignes dont la tâche a besoin, et ajoute une remarque quand les tours se répètent ou n’apportent rien de neuf |
| Le modèle dit avoir terminé | Vérifie le travail à partir d’une liste de contrôle tirée de votre demande ; les lacunes renvoient l’agent au travail |
| `/done` ou fin de session | Tire des leçons de la session avec vos propres mots ; les sessions suivantes rappellent celles qui correspondent |

Besydr crée et fait aussi avancer le plan qu’affiche `/plan`. Une nouvelle configuration inclut Besydr, et Octomind le télécharge à la première utilisation ; un seul serveur Besydr sert ensuite toutes vos sessions. Mettez `enabled = false` dans son entrée pour faire tourner une simple boucle d’agent sans lui. [Comment Octomind exécute Besydr](doc/usage/14-supervisor.fr.md) · [Protocole des plugins](doc/integration/05-plugins.fr.md) · [Apprentissage](doc/usage/13-learning.fr.md) · [Documentation de Besydr](https://besydr.com/docs)

## Pourquoi Octomind ?

Octomind est conçu pour les longues tâches et les exécutions que personne ne surveille :

- **Des règles dans un fichier plutôt que des demandes d’approbation.** Les [garde-fous](doc/usage/18-guardrails.fr.md) sont des règles TOML et des scripts : les guards s’exécutent avant un appel d’outil, les hooks après son résultat, les validateurs après un tour. Personne n’a à cliquer sur quoi que ce soit, ils fonctionnent donc aussi en CI, dans des démons et lors d’exécutions planifiées.
- **Des benchmarks publiés.** Les tâches, les relevés par tour et un guide de reproduction sont liés depuis les [benchmarks](#benchmarks).
- **Des agents prêts à l’emploi.** `octomind run developer` récupère dans un [tap](doc/integration/04-tap-system.fr.md) un agent prêt à l’emploi (prompt, modèle, serveurs MCP, permissions d’outils). Un agent est un fichier, `agents/<name>/default.toml`, et ses spécialités sont des compétences chargées quand votre demande y correspond ; un tap privé peut ajouter des variantes comme `acme:reviewer`. Publiez le vôtre avec un seul dépôt.
- **Des sessions longues.** La [compression](doc/usage/08-compression.fr.md) raccourcit la partie ancienne d’une longue conversation et garde la tâche et vos derniers messages.
- **Apprend le projet pendant que vous travaillez.** Grâce à [Besydr](https://besydr.com), les corrections et les règles que vous énoncez deviennent des leçons, citées avec vos propres mots et limitées au projet et au rôle, qui reviennent dans les sessions suivantes. [Apprentissage](doc/usage/13-learning.fr.md)
- **Tout modèle, tout budget.** Utilisez le hub Octomind ou votre propre clé (OpenRouter, Anthropic, OpenAI, DeepSeek, Ollama, etc.), choisissez un modèle par rôle et plafonnez les dépenses par requête et par session. À la limite de session, une session en terminal demande y/N ; à la limite de requête, elle arrête la requête. Une exécution non interactive s’arrête avec le code de sortie 75 à l’une ou l’autre limite.
- **Une configuration en TOML simple.** Vous définissez modèles, outils, rôles, garde-fous et budgets dans des fichiers TOML, sans écrire de code.

```bash
# Interactif
octomind run developer

# Non interactif : CI, scripts, automatisation
echo "Explain the auth module" | octomind run developer --format plain

# Démon : il reste actif, vous lui parlez depuis un autre terminal
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## Démarrage rapide

**1. Installer** (macOS, Linux) :

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Sous Windows, dans PowerShell :

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

Sur macOS, vous pouvez aussi installer avec Homebrew :

```bash
brew install muvon/tap/octomind
```

**2. Choisissez d’où viennent les modèles.** Lancez octomind une fois dans un terminal :

```bash
octomind
```

Avant d’écrire une configuration, le premier lancement interactif demande où prendre les modèles :

- **Hub Octomind** (recommandé) : une connexion dans le navigateur, `auto` choisit un modèle pour chaque tâche, payé avec des crédits que vous achetez.
- **Votre propre fournisseur** : OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud et tous les autres fournisseurs pris en charge par octomind. Octomind demande la clé en saisie masquée, l’enregistre dans son propre `.env` (lisible par vous seul) et liste les modèles du fournisseur parmi lesquels choisir. Un même modèle peut servir à l’agent principal et à la compression, ou vous choisissez chacun.
- **Sur cet ordinateur** : choisissez `local` pour tout serveur de modèles que vous faites tourner. Il ne demande pas de clé et liste les modèles de ce serveur. L’adresse par défaut est `localhost:11434`, celle qu’utilise Ollama ; définissez `LOCAL_API_URL` pour un autre serveur. Besydr a ses propres réglages de modèles.
- **Ignorer** : conserver les valeurs livrées par défaut (`octohub:auto`).

Exécutez `octomind configure` pour changer cela plus tard. Les scripts, les entrées redirigées et les exécutions avec `--format` ne voient jamais cet écran ; ils utilisent la configuration par défaut.

**3. Lancez un agent** dans votre projet :

```bash
cd ~/your/project
octomind run developer
```

Vous êtes maintenant dans une session avec l’agent `developer`. Il lit votre code et exécute lui-même des commandes. L’interface est une simple invite en ligne avec rendu markdown : pas de TUI à apprendre, elle fonctionne donc via SSH, dans `tmux` et dans les journaux de CI. La première fois que vous lancez un agent, il peut installer ses outils et demander des identifiants.

> `developer` vient du tap par défaut [`muvon/tap`](https://github.com/muvon/octomind-tap), pas de votre configuration locale. Un simple `octomind run` démarre le `default` de la configuration, `assistant`, l’assistant global. Un rôle de votre configuration portant le même nom qu’un agent d’un tap a la priorité sur celui-ci.

## Benchmarks

Mesuré avec [octobench](https://github.com/Muvon/octobench), un benchmark construit à partir de pull requests fusionnées de projets open source. Chaque agent travaille dans le dépôt tel qu’il était avant la correction ; des tests tenus à l’écart, issus de la correction fusionnée, décident de la réussite ou de l’échec. Ce sont des résultats publiés, pas une mesure de ce checkout.

### Octomind face à Codex CLI, Freehand et Pi avec le même modèle

La suite GOLD d’octobench comprend 13 tâches isolées et deux séquences de 15 tours qui débordent la fenêtre de contexte du modèle. Pour chaque modèle, Octomind et un autre client ont exécuté la suite cinq fois avec le même effort de raisonnement et la même fenêtre de contexte, entre le 8 novembre et le 23 décembre 2026. Pi et Codex CLI ont ensuite exécuté la suite sur gpt-6.3-astra comme seconde paire, cinq fois également, entre le 23 et le 27 décembre. Une résolution est une tâche isolée réussie ou un tour de séquence réussi.

| Modèle | Client | Exécutions isolées résolues | Tours de séquence réussis | Tokens par résolution | Coût par résolution |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3,4 M | 0,59 $ |
| | Octomind | 38/65 | 140/140 | 2,2 M | 0,45 $ |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3,0 M | 1,85 $ |
| | Octomind | 53/65 | 134/140 | 1,5 M | 1,15 $ |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1,7 M | 1,45 $ |
| | Octomind | 54/65 | 137/140 | 1,7 M | 1,37 $ |
| gpt-6.3-astra, seconde paire | Pi | 56/65 | 140/140 | 3,1 M | 1,88 $ |
| | Codex CLI | 53/65 | 140/140 | 2,9 M | 1,81 $ |

- **Autant de résolutions, moins de tokens que Codex CLI.** Sur gpt-6.1-sol, les deux clients ont résolu 38 exécutions isolées sur 65 et les 140 tours de séquence notés. Un tour a utilisé 76,6 M tokens avec Octomind et 122,4 M avec Codex CLI.
- **L’écart de résolution sur gpt-6.2-astra n’est pas une différence nette.** Codex CLI a résolu 56 exécutions isolées et Octomind 53 ; le test apparié d’octobench donne p=0,45. Un tour a utilisé 54,5 M tokens avec Octomind et 114,8 M avec Codex CLI.
- **Proche de Freehand sur gpt-6.3-astra.** Les deux ont résolu 54 exécutions isolées sur 65. Un tour a coûté 52,47 $ avec Octomind et 56,05 $ avec Freehand : les totaux de tokens étaient proches, mais Freehand en a payé davantage au plein prix d’entrée et a produit plus de sortie ([pourquoi le coût diffère](https://octomind.run/blog/octomind-vs-freehand)). Octomind a manqué trois tours de séquence et Freehand aucun ; les trois échecs portaient sur des vérifications que le prompt initial ne mentionnait pas ([amendement au protocole](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)).
- **Octomind a utilisé moins de tokens sur la séquence la plus longue, Freehand sur la plupart des autres éléments.** La séquence DuckDB a pris en médiane 16,3 M tokens avec Octomind et 29,9 M avec Freehand. Freehand a utilisé moins de tokens sur la séquence ESLint (2,4 M contre 5,6 M) et sur 12 des 13 tâches isolées. Élément par élément, sur le travail que les deux ont résolu, Freehand a aussi été moins cher (indice de coût relatif 0,82 contre 1,09), et ses tours ont pris moins de temps d’agent (2,8 heures contre 3,6).
- **Pi et Codex CLI ont été exécutés sur gpt-6.3-astra comme une paire distincte.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) a résolu 56 exécutions isolées sur 65 et Codex CLI 53, ce qui n’est pas une différence nette ; les deux ont réussi les 140 tours de séquence notés. Un tour a utilisé 120,9 M tokens avec Pi et 110,8 M avec Codex CLI, presque tous lus depuis le cache, et a pris 4,3 et 3,1 heures de temps d’agent. Un tour de la première paire a utilisé 63,2 M tokens avec Octomind et 64,8 M avec Freehand. Les paires ont été exécutées à des dates différentes et un prompt ESLint était formulé autrement ([amendement au protocole](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)) : les chiffres de paires différentes donnent un ordre de grandeur et ne sont pas une comparaison contrôlée.
- **Chaque tour est publié.** Fiches de résultats : [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra). Relevés par tour : Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md). Comment la suite a été choisie : [GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md).

### Quatre agents sur 25 tâches

L’exécution du 30 juillet 2026 : **25 tâches tirées de pull requests fusionnées** en Python, PHP, Rust, C++ et JavaScript, quatre agents. Claude Code, Codex et opencode ont tourné sans réglage. Octomind a tourné avec des paramètres ajustés pour glm-5.2 et dans une version dotée d’une vérification supplémentaire qui renvoie l’agent au travail quand il s’arrête trop tôt.

| | résolues | juge Σ / 2500 | coût | durée |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | 63,43 $ | 3,6 h |
| claude code + claude-opus-5 | 23/25 | 2262 | 81,79 $ | 6,7 h |
| codex + gpt-5.6-sol | 21/25 | 2127 | 14,86 $ | 1,0 h |
| opencode + glm-5.2 | 19/25 | 2093 | 129,54 $ | 3,3 h |

- **Le harnais compte.** opencode utilisait le même modèle et le même point de terminaison ; octomind a résolu 24 tâches contre 19 pour environ la moitié du coût. La comparaison porte sur des harnais entiers, paramètres ajustés d’octomind compris, et non sur des fonctions isolées.
- **Pas de cache de prompt pour glm-5.2.** Il a payé le plein tarif d’entrée, tandis qu’Opus facturait environ 97 % de ses relectures de contexte au tarif du cache. octomind a tout de même devancé claude code sur les résolutions, le coût et la durée. codex a été moins cher et plus rapide, et a résolu moins de tâches.
- **Reproductible.** Tableau par cas, artefacts et guide de reproduction : [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Contexte : [article de blog](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Garde-fous en code

Placez un fichier `.agents/guardrails.toml` dans votre dépôt, et Octomind applique ses règles à chaque session que vous y démarrez. Aucun code à compiler ni plugin à installer.

```toml
# Refus avant l’appel : bloquer une catégorie d’appels avant leur exécution
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Règle conditionnelle : ne s’applique qu’après un git status exécuté par l’agent dans cette session
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| Couche | Quand elle s’exécute | Ce qu’elle fait |
|---|---|---|
| **Guards** | Avant un appel d’outil | Bloquent un appel selon sa capacité (le genre d’outil, comme `shell`), ses arguments (regex) et ce qui a déjà tourné dans la session. L’agent reçoit votre message au lieu d’un résultat. |
| **Hooks** | Après un résultat d’outil | Exécutent votre script. S’il quitte avec un code non nul, l’agent reçoit son stdout comme message et peut corriger une erreur de lint ou de format dans le même tour. |
| **Validateurs** | Après un tour | Exécutent votre script quand l’agent termine. S’il quitte avec un code non nul, l’agent reçoit son stdout et démarre un autre tour, personne n’a donc à approuver le changement à la main. |

Si vous connaissez les hooks de Claude Code : les guards sont des refus `PreToolUse` déclarés en TOML, les hooks correspondent à `PostToolUse`, les validateurs à `Stop` ; aucun script n’est nécessaire pour les cas courants.

Exemples de scripts de hooks et de validateurs : [guide des garde-fous](doc/usage/18-guardrails.fr.md).

## Un harnais, cinq surfaces

Vos rôles, outils et garde-fous fonctionnent de la même façon dans les cinq.

| Surface | Usage | Documentation |
|---|---|---|
| CLI interactive | Travail quotidien, tout domaine | [Sessions](doc/usage/05-sessions.fr.md) |
| Non interactif (`--format plain` / `jsonl`) | CI, scripts, tâches planifiées | [Référence de la CLI](doc/reference/01-cli-reference.fr.md) |
| Démon + `send` | Agents en arrière-plan, surveillance continue | [Démon et hooks](doc/integration/03-daemon-and-hooks.fr.md) |
| WebSocket (`octomind server`) | Plugins d’IDE, tableaux de bord, intégrations | [Serveur WebSocket](doc/integration/01-websocket-server.fr.md) |
| ACP (`octomind acp`) | Agent dans Zed, JetBrains, VS Code, Neovim ou tout éditeur ACP | [Protocole ACP](doc/integration/02-acp-protocol.fr.md) |

Besoin de résultats lisibles par une machine ? Passez `--schema schema.json` pour contraindre la réponse finale à un JSON Schema (nécessite un modèle prenant en charge les sorties structurées). Voir [Sortie structurée](doc/usage/11-structured-output.fr.md).

## Fonctionnalités

| Fonctionnalité | Ce que vous obtenez | En savoir plus |
|---|---|---|
| **Agents et taps** | Agents prêts à l’emploi avec modèle, prompt, serveurs MCP et permissions ; installe leurs dépendances d’outils à la première utilisation | [Système de taps](doc/integration/04-tap-system.fr.md) |
| **Rôles** | Modèle, prompt système et outils propres à chaque rôle | [Rôles](doc/usage/06-roles.fr.md) |
| **Workflows** | Pipelines en plusieurs étapes, chacune avec son modèle et ses outils | [Workflows](doc/usage/09-workflows.fr.md) |
| **Client MCP** | Serveurs stdio et Streamable HTTP, avec OAuth ; activez ou désactivez des serveurs en cours de session | [Outils MCP](doc/usage/07-mcp-tools.fr.md) |
| **Agent Skills** | Compétences `SKILL.md` standard issues de l’espace de noms du tap de la session, du `.agents/skills/` du projet et de `~/.agents/skills/`, dans cet ordre. Elles s’activent à la demande, votre contexte reste donc réduit | [Compétences](doc/usage/15-skills.fr.md) |
| **Outils locaux du projet** | Les scripts exécutables de `.agents/tools/` sont enregistrés automatiquement comme outils | [Outils locaux](doc/usage/17-local-tools.fr.md) |
| **Plugins et `AGENTS.md`** | Agent Plugins (`plugin.json` + compétences + `mcp.json`) venant de taps, de `.agents/plugins/` ou de `~/.config/agents/plugins/` ; le `AGENTS.md` du projet est chargé au début de la session | [Configuration](doc/usage/03-configuration.fr.md) |
| **Besydr** | Planifie le travail, vérifie qu’il est terminé, raccourcit les longues sorties d’outils et conserve des leçons par projet et par rôle. C’est un programme séparé à code source fermé, gratuit avec Octomind pour l’instant, qu’Octomind exécute comme un plugin ; `enabled = false` le désactive | [besydr.com](https://besydr.com), [Comment Octomind l’exécute](doc/usage/14-supervisor.fr.md), [Apprentissage](doc/usage/13-learning.fr.md) |
| **Bac à sable** | `--sandbox` bloque les écritures hors du répertoire de travail, sauf vers quelques chemins comme `~/.local/share` et les dossiers temporaires. Il utilise Landlock (Linux) ou Seatbelt (macOS), et chaque shell, serveur MCP et sous-agent en hérite | [Référence de configuration](doc/reference/03-config-reference.fr.md) |
| **Économie de tokens** | Des coûts calculés avec les tarifs du cache de prompt, et une compression qui s’exécute quand elle devrait économiser plus qu’elle ne coûte | [Économie de tokens](doc/usage/16-token-efficiency.fr.md) |

### Agents

```bash
octomind run developer            # travaux d’ingénierie
octomind run doctor               # questions de santé
octomind run lawyer               # questions juridiques ; les procédures par juridiction sont des compétences
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # précharger une compétence spécialisée
octomind run developer --readonly # seuls les outils marqués en lecture seule peuvent s’exécuter
```

Lancer un agent récupère son manifeste dans le registre de taps, installe les binaires requis, résout les identifiants, démarre les bons serveurs MCP, puis ouvre la session.

Créez et enregistrez le vôtre :

```bash
octomind tap init yourteam/my-tap   # générer la structure, valider, git init et enregistrer en local
octomind tap yourteam/my-tap        # sur une autre machine, après publication sur GitHub
```

Le préfixe `octomind-` est ajouté automatiquement : `yourteam/my-tap` correspond au dépôt
`yourteam/octomind-my-tap`.

## Installation

| Méthode | Commande |
|---|---|
| **Script d’installation** (recommandé) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Script d’installation** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket` puis `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **Depuis les sources** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

Le script d’installation détecte votre système et votre architecture (Linux sur x86_64/aarch64, macOS sur Apple Silicon) et installe dans `~/.local/bin/`. Passez `--install-dir <DIR>` ou définissez `OCTOMIND_INSTALL_DIR` pour changer d’emplacement. Sous Windows (x86_64/aarch64), `install.ps1` installe dans `%LOCALAPPDATA%\octomind\bin` et l’ajoute au `PATH` de votre utilisateur ; il respecte aussi `OCTOMIND_INSTALL_DIR` et `OCTOMIND_VERSION`. `install.sh` fonctionne toujours depuis Git Bash ou MSYS2.

**Commande introuvable ?** Ajoutez le répertoire d’installation à votre `PATH` :

```bash
export PATH="$HOME/.local/bin:$PATH"
```

La compilation depuis les sources nécessite `protoc` ; voir [Compiler depuis les sources](doc/dev/01-building-from-source.fr.md) pour les prérequis de chaque système.

Vérification :

```bash
octomind --version
octomind config      # générer la configuration par défaut
octomind run         # démarrer votre première session
```

Complétion pour le shell : `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Accès aux modèles

Exécutez `octomind configure` à tout moment pour passer du hub à votre propre fournisseur et inversement. Cela ne change que les deux noms de modèles (principal, compression) et conserve le reste de votre configuration, commentaires compris.

**Hub Octomind** : choisissez le hub dans `octomind configure`, ou exécutez `octomind login` (vous confirmez un code dans le navigateur, comme avec `gh auth login`). Dans les deux cas, la clé du hub est enregistrée sur votre machine. La configuration par défaut utilise déjà `octohub:auto`. [En savoir plus](https://octomind.run/hub).

**Votre propre clé** : choisissez votre fournisseur dans `octomind configure`. Pour le configurer à la main, définissez la variable d’environnement du fournisseur (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) et faites pointer les tables de modèles vers lui. Le profil de compression utilise aussi `octohub:auto` par défaut, modifiez donc les deux :

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

Détails sur les fournisseurs et les réglages par rôle : [Fournisseurs et modèles](doc/usage/04-providers.fr.md).

## Configuration

La configuration se trouve dans `~/.local/share/octomind/config/config.toml` sous macOS et Linux, et sous `%LOCALAPPDATA%/octomind/config/` sous Windows. Définissez `OCTOMIND_DATA_DIR` pour changer le dossier de données.

```bash
octomind config --show       # afficher la configuration actuelle
octomind config --validate   # valider la configuration
```

Remplacez n’importe quelle valeur pour une seule exécution avec `-c` :

```bash
octomind run -c max_identical_rounds=0
```

Sous Unix, vérifiez que le processus en cours est Octomind 0.80.2 ou plus récent ; les versions plus anciennes peuvent s’arrêter à la réception de SIGHUP.
Envoyez ensuite `kill -HUP <pid>` à un `octomind run`, `octomind acp` ou `octomind server` en cours pour
[recharger la configuration sans redémarrer](doc/usage/03-configuration.fr.md#recharger-un-processus-en-marche-unix).

Référence complète : [Référence de configuration](doc/reference/03-config-reference.fr.md) · [Variables d’environnement](doc/reference/04-environment-variables.fr.md).

### Commandes de session

| Commande | Description |
|---|---|
| `/help` | Afficher toutes les commandes |
| `/info` | Consommation de tokens et coûts |
| `/model anthropic:claude-sonnet-5-5` | Changer de modèle en cours de session |
| `/role developer` | Passer à un rôle configuré ou à un agent d’un tap |
| `/new Review auth` | Démarrer une nouvelle session (titre facultatif) |
| `/done` | Forcer la compression du contexte (avec le plugin Besydr, lance aussi l’extraction de leçons) |
| `/exit` | Quitter la session |

Liste complète : [Commandes de session](doc/reference/02-session-commands.fr.md).

### Télémétrie

Octomind transmet des données d’utilisation anonymes : les commandes, outils et modèles utilisés, ainsi que les durées, le nombre de tokens, les types d’erreurs, et le fichier source et la ligne d’Octomind où un panic s’est produit. Il n’envoie jamais votre code, vos prompts, vos chemins de fichiers, les arguments des outils ni les valeurs d’environnement. La première exécution dans un terminal indique une fois que la télémétrie est active, et `OCTOMIND_TELEMETRY=log` affiche les données au lieu de les envoyer. Vous pouvez la désactiver de trois façons :

```bash
export DO_NOT_TRACK=1          # la norme commune à plusieurs outils, respectée en premier
export OCTOMIND_TELEMETRY=0    # pour les commandes suivantes dans ce shell
# ou mettez `telemetry = false` dans config.toml
```

Liste exacte des champs : [Télémétrie](doc/reference/04-environment-variables.fr.md#télémétrie).

## Documentation

| Pour commencer | Pour approfondir | Pour intégrer | Référence |
|---|---|---|---|
| [Installation](doc/usage/01-installation.fr.md) | [Rôles](doc/usage/06-roles.fr.md) | [Serveur WebSocket](doc/integration/01-websocket-server.fr.md) | [CLI](doc/reference/01-cli-reference.fr.md) |
| [Démarrage rapide](doc/usage/02-quickstart.fr.md) | [Workflows](doc/usage/09-workflows.fr.md) | [Protocole ACP](doc/integration/02-acp-protocol.fr.md) | [Configuration](doc/reference/03-config-reference.fr.md) |
| [Configurer](doc/usage/03-configuration.fr.md) | [Compression](doc/usage/08-compression.fr.md) | [Démon et hooks](doc/integration/03-daemon-and-hooks.fr.md) | [Commandes de session](doc/reference/02-session-commands.fr.md) |
| [Fournisseurs et modèles](doc/usage/04-providers.fr.md) | [Garde-fous](doc/usage/18-guardrails.fr.md) | [Intégration aux éditeurs](doc/usage/12-editor-integration.fr.md) | [Variables d’environnement](doc/reference/04-environment-variables.fr.md) |

Index complet : [doc/README.md](doc/README.fr.md) · En ligne : [octomind.run/docs](https://octomind.run/docs/).

## Contribuer

Ce qui aide le plus, ce sont **les agents et les compétences**. Une cardiologue pourrait publier la compétence `doctor-medication-info`, un avocat fiscaliste `lawyer-us-law`, une chercheuse en sécurité `security-code-review`. Il suffit d’un fichier `SKILL.md`, et toute personne confrontée à ce problème dispose d’un agent qui connaît le domaine.

- [Comment écrire un agent de tap](https://github.com/muvon/octomind-tap)
- [Issues ouvertes](https://github.com/muvon/octomind/issues)

Les contributions de code sont aussi les bienvenues. Installez les hooks et lancez la vérification complète avant de pousser :

```bash
pip install pre-commit && pre-commit install
make dev    # contrôle du format, check, Clippy sur 4 jeux de fonctionnalités, tests en mode debug
```

Les commits suivent [Conventional Commits](https://www.conventionalcommits.org). Guide complet, vue d’ensemble de l’architecture et conventions de code : [CONTRIBUTING.md](CONTRIBUTING.md) · fonctionnement interne : [Architecture](doc/dev/02-architecture.fr.md).

La participation à la communauté suit notre [code de conduite](CODE_OF_CONDUCT.md). Signalez les vulnérabilités en privé en suivant la [politique de sécurité](SECURITY.md).

## Licence

Apache License 2.0 — voir [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> par <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Site web</a> · <a href="https://octomind.run/docs/">Documentation</a>
</div>
