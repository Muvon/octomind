# Documentation d’Octomind : agent de code IA open source en CLI

Octomind est un agent de code IA open source et un environnement d’exécution d’agents pour le terminal : un binaire Rust, n’importe quel modèle, des outils
MCP natifs. Ces guides servent à installer, configurer et exploiter l’environnement d’agent en CLI d’Octomind, ou à contribuer à son
code Rust. Commencez par une session dans le terminal, puis suivez les guides d’automatisation, d’intégration et de développement.

## Pour commencer

Installez le binaire et connectez-vous à un compte Octomind pour utiliser le modèle OctoHub livré par défaut :

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` vous demande de confirmer un code dans le navigateur et dans la CLI, puis stocke la clé du hub dans
`config/.env` au niveau utilisateur et les identifiants du compte dans `config/auth.json`. La commande ne change pas votre choix de modèle. Les nouvelles configurations utilisent
`assistant` comme agent par défaut et `octohub:auto` comme nom de modèle. Voir
[Installation](usage/01-installation.fr.md) et [Démarrage rapide](usage/02-quickstart.fr.md) pour la mise en place complète.

## Configurer

Examinez et validez votre configuration avant d’ajouter des rôles ou des outils :

```bash
octomind config --show
octomind config --validate
```

La configuration par défaut se trouve sous `~/.local/share/octomind/config/` sous Linux/macOS et `%LOCALAPPDATA%/octomind/config/` sous
Windows. `OCTOMIND_DATA_DIR` déplace l’état d’Octomind ; par exemple :

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

Voir [Configuration](usage/03-configuration.fr.md) pour la fusion des fichiers et les surcharges, ou [Fournisseurs
d’IA](usage/04-providers.fr.md#bring-your-own-keys) pour fournir vos propres identifiants de fournisseur.

## Exploiter

Créez ou reprenez une session interactive nommée :

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

Dans une session, découvrez les commandes et examinez les outils actifs :

```text
/help
/mcp
/exit
```

Pour automatiser, passez le prompt par stdin et choisissez la sortie `plain` ou `jsonl` :

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`run` prend un argument positionnel de rôle ou de tag, pas un message. Voir [Démon et
hooks](integration/03-daemon-and-hooks.fr.md) pour les workers persistants et [Workflows](usage/09-workflows.fr.md) pour les exécutions
à plusieurs étapes.

## Guide d’utilisation

| Document | Description |
|----------|-------------|
| [Installation](usage/01-installation.fr.md) | Mise en place recommandée, autres installations et complétions du shell |
| [Démarrage rapide](usage/02-quickstart.fr.md) | Première session, commandes courantes et usage non interactif |
| [Configuration](usage/03-configuration.fr.md) | Emplacements de configuration, fusion, modèles, rôles et serveurs MCP |
| [Fournisseurs](usage/04-providers.fr.md) | OctoHub, identifiants de fournisseur, choix du modèle et backends CLI locaux |
| [Sessions](usage/05-sessions.fr.md) | Sessions interactives, persistance et entrées multimodales |
| [Rôles](usage/06-roles.fr.md) | Rôles, prompts, permissions et accès aux outils |
| [Outils MCP](usage/07-mcp-tools.fr.md) | Outils intégrés et gestion des outils à l’exécution |
| [Compression](usage/08-compression.fr.md) | Compression automatique du contexte |
| [Workflows](usage/09-workflows.fr.md) | Workflows de traitement IA à plusieurs étapes |
| [Commandes et agents](usage/10-commands-and-layers.fr.md) | Commandes, agents et prompts personnalisés |
| [Sortie structurée](usage/11-structured-output.fr.md) | Sortie JSON Schema pour l’automatisation |
| [Intégration aux éditeurs](usage/12-editor-integration.fr.md) | Configuration de Neovim, Zed et JetBrains |
| [Apprentissage](usage/13-learning.fr.md) | Leçons des sessions passées, fournies par le plugin Besydr |
| [Plugin Besydr](usage/14-supervisor.fr.md) | Contrôles d’achèvement, planification et condensation, fournis par le plugin Besydr |
| [Compétences](usage/15-skills.fr.md) | Compétences et validateurs qui s’activent automatiquement |
| [Efficacité en tokens](usage/16-token-efficiency.fr.md) | Efficacité du contexte et des capacités |
| [Outils locaux](usage/17-local-tools.fr.md) | Scripts du projet exposés comme outils MCP |
| [Garde-fous](usage/18-guardrails.fr.md) | Politiques et hooks de projet déterministes |

## Guide d’intégration

| Document | Description |
|----------|-------------|
| [Serveur WebSocket](integration/01-websocket-server.fr.md) | Sessions à distance par WebSocket |
| [Protocole ACP](integration/02-acp-protocol.fr.md) | Intégration de l’Agent Client Protocol |
| [Démon et hooks](integration/03-daemon-and-hooks.fr.md) | Sessions de longue durée et écoute de webhooks |
| [Système de taps](integration/04-tap-system.fr.md) | Registres d’agents, de compétences, de capacités et de workflows |
| [Plugins](integration/05-plugins.fr.md) | Référence pour écrire un plugin : événements, effets et configuration |

## Cas d’usage

| Document | Description |
|----------|-------------|
| [Revue de code CI/CD](use-cases/01-ci-cd-code-review.fr.md) | Revue automatisée avec sortie structurée |
| [Agent piloté par événements](use-cases/02-event-driven-agent.fr.md) | Sessions démon déclenchées par des webhooks |
| [Workflow personnalisé](use-cases/03-custom-development-workflow.fr.md) | Workflows de développement en plusieurs phases |
| [Tableau de bord web](use-cases/04-web-dashboard-integration.fr.md) | Intégrer des sessions par WebSocket |
| [Délégation multi-agents](use-cases/05-multi-agent-delegation.fr.md) | Déléguer du travail à des agents spécialisés |
| [Serveurs MCP dynamiques](use-cases/06-dynamic-mcp-servers.fr.md) | Configurer les serveurs d’outils à l’exécution |
| [Tâches planifiées](use-cases/07-scheduled-tasks.fr.md) | Messages programmés et travail récurrent |
| [Développement de longue durée](use-cases/08-long-running-development.fr.md) | Sessions nommées et reprise de workflows |
| [Hooks personnalisés](use-cases/09-custom-hooks.fr.md) | Intégration de webhooks par scripts |
| [Agent sûr : bac à sable et garde-fous](use-cases/10-safe-agent-sandbox-and-guardrails.fr.md) | Bloquer les commandes destructrices et vérifier le travail de l’agent |
| [Dépenses IA prévisibles](use-cases/11-keep-ai-spend-predictable.fr.md) | Points de contrôle de dépense, modèles par rôle et rapports d’utilisation |
| [Que « terminé » veuille dire terminé](use-cases/12-make-done-mean-done.fr.md) | Contrôle d’achèvement, vérification du plan et validateur de tests |
| [Conventions du projet en compétences](use-cases/13-teach-project-conventions-with-skills.fr.md) | Compétences auto-activées et validateurs de conventions |
| [Apprendre des sessions passées](use-cases/14-learn-from-past-sessions.fr.md) | Reporter les corrections dans la session suivante |
| [Scripts du projet comme outils](use-cases/15-expose-project-scripts-as-tools.fr.md) | Laisser l’agent lancer vos vérifications par des outils locaux |
| [Créer et partager un agent](use-cases/16-build-and-share-an-agent.fr.md) | Créer, publier et installer un agent de tap |
| [Comprendre une base de code](use-cases/17-understand-an-unfamiliar-codebase.fr.md) | Découverte d’un dépôt inconnu appuyée sur les sources |
| [Code privé, modèles locaux](use-cases/18-private-code-with-local-models.fr.md) | Envoyer les rôles privés vers Ollama, les autres vers le cloud |
| [Second avis par répartition en parallèle](use-cases/19-compare-models-with-parallel-fanout.fr.md) | Branches parallèles et étape de juge |
| [Recherche avec répartition en parallèle dynamique](use-cases/20-research-a-topic-with-dynamic-fanout.fr.md) | Enquêtes parallèles pilotées par un planificateur |
| [Boucle implémenter, relire, corriger](use-cases/21-implement-review-fix-loop.fr.md) | Workflow en graphe borné jusqu’à la validation de la revue |
| [Notes de version depuis l’historique Git](use-cases/22-release-notes-from-git-history.fr.md) | Brouillons simples et données de version validées par schéma |

## Guide de développement

| Document | Description |
|----------|-------------|
| [Compiler depuis les sources](dev/01-building-from-source.fr.md) | Mise en place de Rust et builds de développement |
| [Architecture](dev/02-architecture.fr.md) | Modules source et flux internes |
| [Développement de serveurs MCP](dev/03-mcp-server-development.fr.md) | Créer des serveurs MCP pour Octomind |
| [Benchmark d’apprentissage](dev/05-learning-benchmark.fr.md) | Benchmark de contrat de récupération et de consolidation |

## Questions fréquentes

Si le shell ne trouve pas le binaire après l’installation par défaut, ajoutez le répertoire de l’installateur au path du
shell courant :

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Si la connexion ne peut pas ouvrir un navigateur local, affichez plutôt l’URL :

```bash
octomind login --no-browser
```

Si une commande avec pipe se fige, assurez-vous que son producteur ferme stdin ; Octomind lit le prompt complet avant de démarrer. Pour
les erreurs de configuration et d’identifiants, commencez par `octomind config --validate` ci-dessus et les guides ci-dessous.

## Dépannage et référence

| Document | Description |
|----------|-------------|
| [Problèmes courants](troubleshooting/01-common-issues.fr.md) | Problèmes d’installation, de configuration, de fournisseur et de session |
| [Guide de migration](troubleshooting/02-migration-guide.fr.md) | Mettre à niveau d’anciennes configurations |
| [Référence de la CLI](reference/01-cli-reference.fr.md) | Sous-commandes et options de la CLI |
| [Commandes de session](reference/02-session-commands.fr.md) | Commandes slash interactives |
| [Référence de configuration](reference/03-config-reference.fr.md) | Champs de configuration et valeurs par défaut |
| [Variables d’environnement](reference/04-environment-variables.fr.md) | Identifiants, surcharges et variables d’exécution |

## Voir aussi

- [Architecture](dev/02-architecture.fr.md)
- [Référence de la CLI](reference/01-cli-reference.fr.md)
- [Problèmes courants](troubleshooting/01-common-issues.fr.md)
- [Dépôt GitHub](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [Bibliothèque de fournisseurs](https://github.com/muvon/octolib)
- [Passerelle OctoHub](https://github.com/Muvon/octohub)
