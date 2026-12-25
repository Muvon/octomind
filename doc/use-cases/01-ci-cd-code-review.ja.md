# CI/CDパイプラインでのAIコードレビュー自動化

このガイドでは、CIパイプラインにOctomindのレビューを追加します。stdinのプロンプト、構造化されたレビュー結果、プルリクエスト向けのシェルのゲートを扱います。

## はじめに

[インストールガイド](../usage/01-installation.ja.md)でOctomindをインストールし、CIランナーで`git`と`jq`を使えるようにします。ローカルで認証し、発行された`OCTOHUB_API_KEY`をCIのシークレット管理に保存します：

```bash
octomind login
```

ログインの出力に、キーを含むファイルが表示されます。同梱のメインモデルは`octohub:auto`です。シークレットをランナー環境の`OCTOHUB_API_KEY`として注入してください。`run`の位置引数はロールまたはtapのタグだけで、プロンプトはstdinから読みます。

## 出力形式を選ぶ

スクリプトを書く前に、次の2点を押さえてください：

1. **`--format plain`はスクリプト向けではなく、人が読むための出力です。** アシスタントの返答は`─────`の横線で囲まれ、
   既定でmarkdownとして描画されます。出力環境が対応していればターミナルの装飾も付きます。`jq`の入力には使えません。
2. **`--format jsonl`がスクリプトで解析できる出力です。** 型タグの付いたJSONオブジェクトを1行に1つずつ*ストリーム*で出力します。
   `assistant`、`cost`、(発生する場合は)`thinking`、`tool_use`、`tool_result`、`status`です。単一のJSON
   オブジェクトではありません。モデルの回答を得るには、ストリームから`assistant`の行を取り出します。

> **構造化出力：** `octomind run --schema <PATH>`はJSON Schemaを読み込み、解決されたモデルがスキーマ制約つきの出力に対応している必要があります。通信の形式は引き続き`--format jsonl`が決め、モデルの応答はJSONLストリーム内の`assistant`イベントに現れます。厳密なスキーマの強制はプロバイダーに要求します。

> **エージェントについて：** 以下のコマンドはtapエージェント`developer`を使います。組み込みの既定tap `muvon/tap`に含まれ、初回使用時にクローンし、その後はバックグラウンドで更新します。[Tapシステム](../integration/04-tap-system.ja.md)を参照してください。

### 基本：stdinからレビューする

プルリクエストのheadをチェックアウトし、対象ブランチを取得します。例では`origin/main`を使います。対象の参照が異なる場合は置き換えてください。浅いチェックアウトでは、Gitが共通の祖先を見つけられるだけの履歴を取得してください。`git diff origin/main...HEAD`の3つのドットは、その祖先と`HEAD`を比較するため、対象ブランチだけの変更はレビューに含まれません。

非対話モードでは、Octomindはメッセージ**全体**を1本のストリームとしてstdinから読みます。パイプとhere-string(`<<<`)を併用しないでください。stdinに届くのは片方だけで、もう一方は何も言わずに捨てられます。diffを含むプロンプト全体を組み立てて、一度だけパイプします：

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

`--format plain`の出力は枠付きで、ターミナルの装飾が付くこともあります。ログを人が読むには問題ありません。プログラムで回答を取り出すときはJSONLを使います。

## 構造化されたレビューを設定する

スキーマファイルを作り、`--schema`で渡し、`--format jsonl`で実行して、ストリームから最後の`assistant`の内容を取り出します：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

それをリポジトリ直下に`review-schema.json`として保存します。次のスクリプトは`ci-review.sh`として保存してください：

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## CIゲートを実行する

スクリプトをリポジトリ直下から実行します。0以外の終了コードでジョブが失敗するようCIを設定してください。

```bash
bash ci-review.sh
```

変更の依頼、または重大度`error`の指摘がある場合、スクリプトは1で終了します。`set -euo pipefail`により、コマンド、プロバイダー、JSON解析の失敗もジョブを失敗させます。人向けの`--format plain`のレビューだけでは、指摘に応じてパイプラインを止めることはできません。

複数ステップのレビューは[独自の開発ワークフロー](03-custom-development-workflow.ja.md)を参照してください。

## CIログを整える

CIの出力を整えるには：

- 非対話モード(stdinをパイプした`--format plain`/`jsonl`)はスピナーやアニメーションを表示しません。それらは対話ターミナルだけに出ます。
- 設定で`log_level = "none"`を設定する(または`octomind config --log-level none`)と、情報ログを抑えられます。
- `--sandbox`フラグ(または設定の`sandbox = true`)でファイルシステムへの書き込みを制限します。OSのポリシーは、作業ツリーと、サンドボックス実装が定めるプラットフォーム固有の状態・一時パスを許可します。Octomindはパイプしたdiffだけでなく、設定されたファイルとシェルのツールを使えます。

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

サンドボックスは対応するLinux/macOSで書き込みを制限します。チェックアウトに加えて状態のパスも許可し、チェックアウトを読み取り専用にはしません。未対応のプラットフォームは警告して、書き込み制限なしで続行します。LinuxもLandlockが使えない場合は、強制なしで続行することがあります。

## よくある質問

- **stdinが空に見えるのはなぜですか。** 空でないプロンプトをパイプしてください。diffは空になることがあるので、ファイルが変わらなくても指示を含めてください。ターミナルのstdinで`--format`を指定すると、デーモンモード以外は失敗します。
- **`jq`が失敗するのはなぜですか。** JSONLはストリームとして解析し、最後の`assistant`の応答を選んでから、その`content`を解析してください。別々のアシスタントの応答を連結したり、枠付きのplain出力を`jq`に渡したりしないでください。
- **スキーマのリクエストが失敗するのはなぜですか。** 解決されたモデルが構造化出力に対応し、プロバイダーがスキーマを受け付ける必要があります。`--schema`はファイルからJSONオブジェクトを読むもので、plainの出力をJSONLに変えるものではありません。

## 関連項目

- [設定リファレンス](../reference/03-config-reference.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [独自の開発ワークフロー](03-custom-development-workflow.ja.md)
