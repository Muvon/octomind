# 학습 벤치마크: 학습 시스템과 함께 이동

학습 시스템과, 그 검색·통합을 테스트하던 벤치마크는 더 이상 이 저장소에 없습니다. Octomind는 이제 스스로 세션 간
학습을 하지 않습니다. 학습은 Besydr 플러그인이 제공합니다. [세션 간 학습](../usage/13-learning.ko.md)과
[Besydr의 학습 페이지](https://besydr.com/docs/learning)를 참고하십시오.

이 페이지가 설명하던 테스트 하네스(`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`)와 환경 변수
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON`, `LONGMEMEVAL_EXPECTED_SHA256`은 더 이상 여기에 없습니다. Besydr
문서는 학습 벤치마크를 설명하지 않으므로 안내할 대상이 없습니다.

이 저장소의 플러그인 테스트는 `src/plugins/`의 프로토콜과 호스트를 다룹니다.
[아키텍처](02-architecture.ko.md)를 참고하십시오.
