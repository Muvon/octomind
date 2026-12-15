# Бенчмарк обучения: переехал вместе с системой обучения

Система обучения и бенчмарки её поиска и консолидации больше не входят в этот репозиторий. Octomind сам ничего не хранит
между сессиями. Обучение обеспечивает плагин Besydr; см. [Межсессионное обучение](../usage/13-learning.ru.md) и [страницу
Besydr об обучении](https://besydr.com/docs/learning).

Тестовые обвязки, которые описывала эта страница (`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`), и переменные окружения
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON` и `LONGMEMEVAL_EXPECTED_SHA256` здесь больше не существуют.
Документация Besydr не описывает бенчмарк для его обучения, так что указать на него нечего.

Что этот репозиторий по-прежнему тестирует в плагинах — протокол и хост, в `src/plugins/`. См.
[Архитектуру](02-architecture.ru.md) и `plugin-spec.md` в корне репозитория.
