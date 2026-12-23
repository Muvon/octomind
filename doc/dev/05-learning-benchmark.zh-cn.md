# 学习基准测试：已随学习系统迁出

学习系统以及测试其检索与整合的基准测试，已不再属于本仓库。Octomind 现在不会自行跨会话存储任何内容。学习功能由 Besydr 插件提供；参见
[跨会话学习](../usage/13-learning.zh-cn.md) 和 [Besydr 的学习页面](https://besydr.com/docs/learning)。

本页以前描述的测试工具（`compact_learning_retrieval_frontier`、
`compact_longmemeval_oracle_retrieval`、`compact_consolidation_precision`）以及环境变量
`LEARNING_BENCH_LIVE`、`LEARNING_BENCH_MODEL`、`LEARNING_BENCH_SPLIT`、`LEARNING_BENCH_REWRITE_CACHE`、
`LEARNING_BENCH_REPORT`、`LONGMEMEVAL_ORACLE_JSON` 和 `LONGMEMEVAL_EXPECTED_SHA256` 在这里已不存在。Besydr 的
文档没有描述其学习功能的基准测试，因此无处可指。

本仓库在插件方面仍然测试的是协议和宿主，位于 `src/plugins/`。参见
[架构](02-architecture.zh-cn.md) 以及仓库根目录下的 `plugin-spec.md`。
