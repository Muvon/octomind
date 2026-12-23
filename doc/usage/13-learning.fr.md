# Apprentissage entre sessions : la mémoire de l’agent d’une session à l’autre

L’apprentissage entre sessions conserve sous forme de leçons les corrections et règles que vous donnez à un agent, et ajoute à son contexte
celles qui conviennent à une demande ultérieure. Octomind ne le fait plus lui-même. Le plugin Besydr
s’en charge. Cette page explique comment l’obtenir, comment le désactiver et où sont passés les paramètres.

## D’où il vient

Besydr est un programme distinct qu’Octomind exécute comme plugin. Une nouvelle configuration le liste dans la clé racine `plugins`, et
Octomind télécharge le programme à la première utilisation s’il n’est pas installé. Voir [Superviseur](14-supervisor.fr.md) pour la façon dont Octomind
liste et lance le plugin et ce qui se passe en cas d’échec.

L’apprentissage est activé par défaut dans Besydr. Les pages de Besydr expliquent ce qui est stocké, comment les leçons sont extraites, rappelées et
retirées, et comment les inspecter :

- [Apprentissage](https://besydr.com/docs/learning) : types de leçon, portée, stockage, rappel, conservation et règles générées.
- [Configuration](https://besydr.com/docs/configuration) : les paramètres `[learning]` et `[learning.evolution]`.

## Commandes

Quand Besydr est connecté, le plugin enregistre `/learning` dans la session, avec les sous-commandes `list`, `show`, `delete`,
`clear` et `evolution`. Elles sont listées sur la page Besydr ci-dessus. Sans le plugin, Octomind n’a pas de commande `/learning`,
et la commande cachée `octomind distill` a disparu.

L’extraction suit toujours votre session : `/done` demande à Octomind de compacter la conversation, et Octomind prévient le plugin
avant de replier quoi que ce soit.

## Le désactiver

Pour désactiver seulement l’apprentissage, mettez `[learning] enabled = false` dans le fichier de configuration de Besydr. Pour désactiver Besydr
entièrement, mettez `enabled = false` sur son entrée `plugins` dans `config.toml`, ou supprimez l’entrée. Sans plugin, Octomind
ne conserve rien par lui-même d’une session à l’autre.

## Où sont passés les paramètres

Les tables `[supervisor.learning]` ont disparu de `config.toml` depuis la version 32 de la configuration. Quand Octomind met une
configuration à niveau, il enregistre les tables supprimées telles quelles dans `besydr-carry/supervisor.toml`, dans le dossier qui contient
`config.toml`. Besydr lit ce fichier une fois, à sa première exécution, et reprend les paramètres correspondants dans son propre
fichier de configuration.

Les leçons qu’Octomind avait apprises auparavant sont importées par Besydr à sa première exécution. Elles vivent ensuite dans le répertoire de
données de Besydr.

## Voir aussi

- [Superviseur](14-supervisor.fr.md)
- [Compétences](15-skills.fr.md)
- [Garde-fous](18-guardrails.fr.md)
- [Commandes de session](../reference/02-session-commands.fr.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
