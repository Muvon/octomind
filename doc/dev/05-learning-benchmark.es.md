# Benchmark de aprendizaje: se movió con el sistema de aprendizaje

El sistema de aprendizaje, y los benchmarks que probaban su recuperación y consolidación, ya no forman parte de este
repositorio. Octomind ya no guarda nada entre sesiones por sí mismo. El aprendizaje lo aporta el plugin Besydr; consulta
[Aprendizaje entre sesiones](../usage/13-learning.es.md) y [la página de aprendizaje de Besydr](https://besydr.com/docs/learning).

Los arneses de prueba que esta página describía (`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`) y las variables de entorno
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON` y `LONGMEMEVAL_EXPECTED_SHA256` ya no existen aquí. La
documentación de Besydr no describe un benchmark para su aprendizaje, así que no hay ninguno al que remitir.

Lo que este repositorio sigue probando sobre plugins es el protocolo y el host, en `src/plugins/`. Consulta
[Arquitectura](02-architecture.es.md) y `plugin-spec.md` en la raíz del repositorio.
