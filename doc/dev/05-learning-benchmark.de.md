# Lern-Benchmark: mit dem Lernsystem umgezogen

Das Lernsystem und die Benchmarks, die seinen Abruf und seine Konsolidierung getestet haben, sind nicht mehr Teil dieses
Repositorys. Octomind speichert von sich aus nichts über Sitzungen hinweg. Das Besydr-Plugin liefert das Lernen; siehe
[Sitzungsübergreifendes Lernen](../usage/13-learning.de.md) und [die Lernseite von Besydr](https://besydr.com/docs/learning).

Die Testharnesses, die diese Seite früher beschrieb (`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`), und die Umgebungsvariablen
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON` und `LONGMEMEVAL_EXPECTED_SHA256` gibt es hier nicht mehr. Die
Dokumentation von Besydr beschreibt keinen Benchmark für sein Lernen, es gibt also keinen, auf den wir verweisen könnten.

Was dieses Repository bei Plugins noch testet, sind das Protokoll und der Host, in `src/plugins/`. Siehe
[Architektur](02-architecture.de.md) und `plugin-spec.md` im Wurzelverzeichnis des Repositorys.
