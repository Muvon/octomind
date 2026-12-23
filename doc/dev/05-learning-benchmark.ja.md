# 学習ベンチマーク：学習システムとともに移動しました

学習システムと、その検索と統合をテストしたベンチマークは、このリポジトリには含まれなくなりました。Octomind自体はセッションをまたいで何も保存しません。学習はBesydrプラグインが提供します。[セッションをまたぐ学習](../usage/13-learning.ja.md)と[Besydrの学習ページ](https://besydr.com/docs/learning)を参照してください。

このページがかつて説明していたテストハーネス(`compact_learning_retrieval_frontier`、`compact_longmemeval_oracle_retrieval`、`compact_consolidation_precision`)と、環境変数`LEARNING_BENCH_LIVE`、`LEARNING_BENCH_MODEL`、`LEARNING_BENCH_SPLIT`、`LEARNING_BENCH_REWRITE_CACHE`、`LEARNING_BENCH_REPORT`、`LONGMEMEVAL_ORACLE_JSON`、`LONGMEMEVAL_EXPECTED_SHA256`は、ここにはもうありません。Besydrのドキュメントは学習のベンチマークを説明していないため、参照先はありません。

このリポジトリがプラグインについて今もテストするのは、`src/plugins/`のプロトコルとホストです。[アーキテクチャ](02-architecture.ja.md)とリポジトリ直下の`plugin-spec.md`を参照してください。
