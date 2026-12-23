# 學習基準測試：隨學習系統一併移出

學習系統，以及測試其檢索與整併的基準測試，已不在本儲存庫中。Octomind 現在不會自行跨工作階段儲存任何東西。學習功能由 Besydr 外掛提供；見[跨工作階段學習](../usage/13-learning.zh-tw.md)和 [Besydr 的學習頁面](https://besydr.com/docs/learning)。

本頁原本描述的測試框架（`compact_learning_retrieval_frontier`、`compact_longmemeval_oracle_retrieval`、`compact_consolidation_precision`）以及環境變數 `LEARNING_BENCH_LIVE`、`LEARNING_BENCH_MODEL`、`LEARNING_BENCH_SPLIT`、`LEARNING_BENCH_REWRITE_CACHE`、`LEARNING_BENCH_REPORT`、`LONGMEMEVAL_ORACLE_JSON` 和 `LONGMEMEVAL_EXPECTED_SHA256` 在此已不存在。Besydr 的文件沒有描述其學習功能的基準測試，因此沒有可指向的對象。

本儲存庫對外掛仍在測試的是協定和主機，位於 `src/plugins/`。見[架構](02-architecture.zh-tw.md)和儲存庫根目錄的 `plugin-spec.md`。
