# RustでOctomindをソースからビルドする

RustでOctomindをソースからビルドし、変更を提供するときに使うローカルの確認を準備します。プラットフォーム別のビルドも含みます。このガイドは、開発用バイナリが必要な貢献者向けです。

## 前提条件

- **Rust** 1.95以上([rustup.rs](https://rustup.rs))
- **Git**
- **C/C++ツールチェーン**(ネイティブの依存関係用)
  - Linux：`build-essential` / `gcc`
  - macOS：Xcode Command Line Tools(`xcode-select --install`)
- ビルドには、PATH上の**Protocol Buffersコンパイラー(`protoc`)**
- これらのコマンドを起動するテストには、PATH上の**ripgrep**(`rg`)と**ast-grep**

`Cargo.toml`は最低バージョンをRust 1.95と宣言しています。ビルド前にツールを確認してください：

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

テスト用ネイティブライブラリの準備は[よくあるビルドの問題](#common-build-problems)を参照してください。

## ビルド

```bash
git clone https://github.com/muvon/octomind.git
cd octomind

# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Binary location
./target/release/octomind --version
```

どちらも既定で有効な2つのCargo featureが、それぞれ独自の依存関係を必要とするコードを追加します：

| Feature | 追加されるもの |
|---------|------|
| `tui` | 対話型のターミナルセッション：行エディター、markdownとコードの強調表示、画像プレビュー、クリップボード |
| `server` | WebSocketサーバー(`octomind server`) |

リリースビルドは`cargo build --release`(全機能)、`--no-default-features`(ヘッドレス)、`--no-default-features --features server`(サーバー)です。`.github/scripts/build-release-variants.sh`は1つのターゲットで3種類すべてをビルドします。どのビルドにも`run`、`workflow`、`acp`、`compact`は残ります。セッションがこれらをバイナリの子プロセスとして起動するためです。CIはfeatureの組ごとにclippyを実行するので、変更が関わる組を確認してください：

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## コードスタイル

エディターは`rustfmt.toml`と`.editorconfig`に合わせて設定してください。整形と空白のフックがこの方針の一部を強制します。一覧のフックは著作権ヘッダーやエディターのすべての設定は検証しません。

- **スペースではなくタブ** — `rustfmt.toml`で`hard_tabs = true`を設定。
- **改行はLF、UTF-8、末尾改行、120桁まで** — `.editorconfig`で定義。
- **Apache 2.0の著作権ヘッダー** — 新しい`.rs`ファイルはすべて標準のApache Licenseヘッダーで始める必要があります(正確なブロックは`CONTRIBUTING.md`を参照)。

コミット前に`cargo fmt --all`を実行すると整形は自動で行われます。`AGENTS.md`の定めに従い、単体テストの本体は隣の`*_tests.rs`ファイルに置いてください。

## 開発の流れ

`.pre-commit-config.yaml`で宣言されたフラグを使います。`--all-targets --all-features`により、clippyとcheckはテスト、example、featureで切り替わるコードも対象にします。指定しないとフックより弱い確認になります。

```bash
# Check compilation (matches the hook)
cargo check --all-targets --all-features

# Run clippy (linting; warnings treated as errors)
cargo clippy --all-targets --all-features -- -D warnings

# Format code (matches the fmt hook args)
cargo fmt --all

# Run tests
cargo test

# Run a specific test
cargo test directories::tests::test_config_file_path
```

### Makeターゲット

`Makefile`はこれらのコマンドをまとめ、クロスプラットフォームのビルド補助を追加します。また`RUSTFLAGS=-C target-feature=+crt-static`をexportするため、MakeのビルドはCargoの直接ビルドと異なることがあります。ソースからビルドするときに役立つ主なターゲット：

| ターゲット | 動作 |
|--------|--------|
| `make build` | 現在のプラットフォーム向けリリースビルド(`cargo build --release`) |
| `make quick` | デバッグビルド(`cargo build`) |
| `make fmt` | コードを整形(`cargo fmt --all`) |
| `make fmt-check` | ファイルを変更せずに整形を確認 |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | テストを実行(`cargo test --release`) |
| `make dev` | push前のチェック：`fmt-check`、`check`、4つすべてのfeatureの組でのClippy、デバッグテスト。ファイルは変更しません |
| `make pre-commit` | 全ファイルに全pre-commitフックを実行 |
| `make pre-commit-install` | pre-commitのGitフックをインストール |
| `make install` | リリースをビルドし、バイナリを`/usr/local/bin`にコピー(`sudo`を使用) |
| `make install-completions` | シェル補完をインストール |
| `make audit` | `cargo audit`を実行(`cargo-audit`が必要) |

```bash
make help
make quick
make fmt-check
```

## Pre-commitフック

Pre-commitフックは各コミットの前に品質を強制します。インストールは**必須**で、cloneごとに必要です。フックはリポジトリにコミットされないため、インストールするまで`.git/hooks/pre-commit`は存在しません。`git clone`の直後はフックは動きません。

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### 実行される確認

| 確認 | 説明 |
|-------|-------------|
| `cargo fmt` | Rustの整形(`--all`) |
| `cargo clippy` | lint。警告はエラー扱い(`--all-targets --all-features -- -D warnings`) |
| `cargo check` | コンパイル(`--all-targets --all-features`) |
| `check-merge-conflict` | マージ競合のマーカーがないこと |
| `check-toml` | TOMLファイルが正しいこと |
| `check-yaml` | YAMLファイルが正しいこと |
| `check-added-large-files` | 1000 KB(約1 MB)を超えるファイルがないこと |
| `trailing-whitespace` | 行末の空白がないこと |
| `end-of-file-fixer` | ファイルが改行で終わること |

### 手動実行

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## クロスコンパイル

`Makefile`は6つのビルドターゲットを定義し、[`cross`](https://github.com/cross-rs/cross)を使ってCRTの静的リンクを指定します：

- `x86_64-unknown-linux-gnu`、`x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`、`aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin`(macOSホストでのみネイティブビルド)

```bash
# Install Rust targets, cross, and audit tooling
make setup

# Generate Cross.toml (cross-compilation config)
make cross-config

# Build everything (Linux + Windows + macOS-on-macOS)
make build-all

# Or build a single platform group
make build-linux
make build-windows
make build-macos      # macOS host only

# Package release archives into dist/
make dist
```

LinuxとWindowsのターゲットは`cross`のコンテナ内(DockerまたはPodman。`CROSS_CONTAINER_ENGINE`で指定)でビルドします。macOSのターゲットはネイティブでコンパイルし、macOSホストが必要です。

## よくあるビルドの問題

### テストでONNX Runtimeのリンクに失敗する

Linux x86-64のCIジョブはONNX Runtime 1.24.2をダウンロードし、`ORT_LIB_LOCATION`をその静的ライブラリに向けます。この設定をBashで再現するには：

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Windows MSVCでは、CIはダウンロードしたONNXライブラリに合わせて動的CRTフラグを使います。以下をMSVCツールチェーンのあるBashから実行してください。これはMakefileのWindows GNUターゲットとは異なります：

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

WindowsとmacOSは、`ORT_LIB_LOCATION`が未設定ならONNX Runtimeのビルド済み版を使えます。Linux muslのビルドは、ビルド済み版も上記のglibcアーカイブも使えません。[CIのmuslジョブ](../../.github/workflows/ci.yml)と[リリースワークフロー](../../.github/workflows/release.yml)はAlpine上でmusl専用の静的アーカイブをリンクします。[Debianのベンチマーク](../../bench/README.md)は代わりにglibcビルドを使います。

埋め込みのスモークテストは、初回に`muvon/octomind-embed`(約130 MB)をダウンロードすることがあります。CIワークフローはこの重みを`target/`とは別にキャッシュします。プラットフォームごとのキャッシュパスは[ci.yml](../../.github/workflows/ci.yml)を参照してください。

### どのバイナリや設定を使っているか

古いインストール済みリリースを避けるため、バイナリのパスを明示してください。`OCTOMIND_DATA_DIR`は、設定、セッション、学習の記録を含む別のデータルートを選びます：

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## リリースビルドの最適化

`Cargo.toml`の`[profile.release]`セクションは、上記の`cargo build --release`に適用されます：

- LTO有効(リンク時最適化)
- コード生成ユニットは1つ(`codegen-units = 1`)
- `opt-level = "s"`(ベクトル化を保ちつつサイズを最適化)
- `panic = "abort"`(バイナリを小さくする)
- シンボルを削除(`strip = true`)
- `overflow-checks = false`(リリースでは無効)

## プラットフォーム別の参考情報

- **Linux**：Landlockサンドボックス対応(kernel 5.13以上)。適用はkernelの対応状況に依存
- **macOS**：Seatbeltサンドボックス対応
- **Windows**：既定のデータディレクトリは`%LOCALAPPDATA%/octomind`

これらのサンドボックスの仕組みは、サンドボックスを有効にしたときに選ばれます。例：

```bash
./target/debug/octomind run --sandbox
```

## 関連項目

- [アーキテクチャ](02-architecture.ja.md)
- [MCPサーバー開発](03-mcp-server-development.ja.md)
- [Contributing](../../CONTRIBUTING.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
