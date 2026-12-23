# Benchmark de aprendizado: mudou junto com o sistema de aprendizado

O sistema de aprendizado, e os benchmarks que testavam a recuperação e a consolidação dele, não fazem mais parte deste
repositório. O Octomind agora não guarda nada entre sessões por conta própria. O plugin Besydr fornece o aprendizado; veja
[Aprendizado entre sessões](../usage/13-learning.pt-br.md) e [a página de aprendizado do Besydr](https://besydr.com/docs/learning).

Os harnesses de teste que esta página descrevia (`compact_learning_retrieval_frontier`,
`compact_longmemeval_oracle_retrieval`, `compact_consolidation_precision`) e as variáveis de ambiente
`LEARNING_BENCH_LIVE`, `LEARNING_BENCH_MODEL`, `LEARNING_BENCH_SPLIT`, `LEARNING_BENCH_REWRITE_CACHE`,
`LEARNING_BENCH_REPORT`, `LONGMEMEVAL_ORACLE_JSON` e `LONGMEMEVAL_EXPECTED_SHA256` não existem mais aqui. A documentação do
Besydr não descreve um benchmark para o aprendizado dele, então não há o que apontar.

O que este repositório ainda testa sobre plugins é o protocolo e o host, em `src/plugins/`. Veja
[Arquitetura](02-architecture.pt-br.md) e `plugin-spec.md` na raiz do repositório.
