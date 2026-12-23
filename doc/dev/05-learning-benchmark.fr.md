# Benchmark d’apprentissage : déplacé avec le système d’apprentissage

Le système d’apprentissage, et les benchmarks qui testaient sa récupération et sa consolidation, ne font plus partie de ce
dépôt. Octomind ne stocke désormais plus rien par lui-même d’une session à l’autre. Le plugin Besydr fournit l’apprentissage ; voir
[Apprentissage entre sessions](../usage/13-learning.fr.md) et [la page d’apprentissage de Besydr](https://besydr.com/docs/learning).

Les bancs de test que cette page décrivait (`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`) et les variables d’environnement
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON` et `LONGMEMEVAL_EXPECTED_SHA256` n’existent plus ici. La
documentation de Besydr ne décrit aucun benchmark pour son apprentissage, il n’y a donc rien vers quoi renvoyer.

Ce que ce dépôt teste encore au sujet des plugins, ce sont le protocole et l’hôte, dans `src/plugins/`. Voir
[Architecture](02-architecture.fr.md) et `plugin-spec.md` à la racine du dépôt.
