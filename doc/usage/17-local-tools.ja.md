# ローカルツール：プロジェクトのスクリプトをMCPツールにする

ローカルツールを使うと、MCPサーバーの設定を追加せずに、プロジェクトのスクリプトをMCPアクションとして公開できます。スクリプトのヘッダー、入力、出力を扱います。検出と失敗の処理も説明します。

## クイックスタート

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

セッション内で、モデルには`local`サーバーの`echo`が見えます。`/mcp list`(パラメーターのスキーマは`/mcp full`)で検出されたことを確認します：

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

`echo`ツールの引数は次のとおりです：

```json
{"message":"hello","uppercase":true}
```

成功時の結果は`HELLO`です。モデルなしでスクリプトを直接確認するには：

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## ファイルの取り決め

| 項目 | ルール |
|---|---|
| **パス** | `<workdir>/.agents/tools/<tool-name>`(拡張子なし) |
| **ツール名** | ファイル名。`[A-Za-z0-9_-]+`に一致する必要があります。Octomindは、名前が`-`で始まるファイルや、他の文字(拡張子の`.`など)を含むファイルを読み飛ばします。 |
| **実行可能** | Unixでは`chmod +x`が必要で、実行できないファイルは読み飛ばします(debugでログ)。Unix以外(Windowsなど)では実行ビットの確認を省き、存在するファイルは実行可能とみなし、実行できるかはOSが判断します。 |
| **Shebang** | 1行目は`#!...`のshebangでも構いません。ヘッダーの解析では読み飛ばします。Unixのテキストスクリプトにはインタープリターのshebangを使ってください。Windowsの直接起動はBashやshebangの仲介をしません。 |
| **ヘッダー** | 先頭のコメントブロック。コメント接頭辞`#`、`//`、`--`を認識します。解析は、コード、コメント開始後の最初の空行、または80行で止まります。 |

対応するコメント接頭辞があり、インタープリターがインストールされた言語を使ってください。以下の例はBash、Python、Nodeを使います。スクリプトの直接実行はプラットフォームによります。

## ヘッダーの形式

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### タグ

| タグ | 必須 | 備考 |
|---|---|---|
| `@description`(または`@desc`) | はい | 自由な文章。`@`で始まらない継続行はここに追記します。 |
| `@param NAME TYPE DESC`(または`@arg`) | 繰り返し可 | パラメーターを宣言します。下を参照。`@`で始まらない継続行はその説明に追記します。 |

未知のタグはdebugログを出して無視するため、既存のツールを壊さずに形式を拡張できます。

### パラメーターの構文

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **必須** — 名前の前に`*`を付けます(例：`*target`)。octomindが`/mcp full`の出力で必須パラメーターを示す方法と同じです。`*`は名前に直接付けます(`*target`。`* target`は不可)。
- **任意** — 接頭辞なし。これが既定です。
- **TYPE** — `string`、`number`、`integer`、`boolean`、`array`、`object`のいずれか。よくある別名(`str`はstring、`int`はinteger、`num`/`float`はnumber、`bool`はboolean、`list`はarray、`obj`/`map`はobject)は正規化します。省略や不明な型は`string`になります。
- **DESCRIPTION** — 型より後のすべてを半角スペースで連結したもの。ツールのパラメーター説明に表示します。

名前のない単独の`*`(例：`@param * string ...`)や空の`@param`行は、何も言わずに読み飛ばします(debugでログ)。パラメーターが消えたように見えたら、名前の形式を確認してください。

すべての形を含む例：

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### スキーマの生成

ヘッダーは標準のJSON Schemaのツール定義に変換されます：

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

スキーマは、どの値を送るかをモデルに伝えます。ローカルの実行側は、スクリプト起動前に必須項目や型を検証しないため、入力はスクリプト自身で検証してください。任意のパラメーターに既定値は生成されません。この形式のヘッダーでは、配列に要素のスキーマはなく、オブジェクトに入れ子のスキーマもありません。

## 呼び出しの取り決め

モデルがツールを呼ぶと、octomindは次の条件でスクリプトを起動します：

| 経路 | 内容 |
|---|---|
| **stdin** | 全パラメーターのJSONオブジェクト(`{"message":"hi","uppercase":true}`)。1回書き込んでEOF。 |
| **env `OCTOMIND_PARAM_<UPPER>`** | 各パラメーターを別々の環境変数にします。文字列・数値・真偽値は自然な文字列に、配列・オブジェクトはJSON文字列に、`null`は空文字列になります。渡されたキーだけを設定します。 |
| **env `OCTOMIND_TOOL_NAME`** | ツール名。1つのバイナリが複数を扱う場合のためです。 |
| **env `OCTOMIND_WORKDIR`** | セッションの作業ディレクトリ(`cwd`でもあります)。 |
| **stdout** | モデルに見せる結果の内容。 |
| **stderr** | 空白以外のstderrは、成功(exit 0)の実行でも`[stderr]`の印を付けて結果に追加します。モデルに見せたい内容だけをstderrに出し、進捗の雑音を流さないでください。 |
| **終了コード** | 0以外はツールエラー。メッセージは`local tool '<name>' exited with status <status>`で、空でなければ`[stderr]`ブロックと、続けて別の`[stdout]`ブロックが付きます。 |

言語に合う入力方式を選んでください。Bashのスクリプトは通常環境変数を読み、PythonのスクリプトはよくstdinのJSONを解析します。JSONと渡されたパラメーターの変数は呼び出しのたびに届きます。子プロセスは親の環境も引き継ぐため、`OCTOMIND_PARAM_*`をグローバルにexportしないでください。位置引数は渡しません。

### Bashの例(環境変数を使う)

これを`.agents/tools/greet`として保存し、クイックスタートと同じように実行可能にします。

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Pythonの例(stdinのJSON)

これを`.agents/tools/sum-values`として保存します：

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

たとえば保存後に：

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

結果は`6`です。

### Nodeの例

これを`.agents/tools/capitalize`として保存し、実行可能にします：

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## 検出とライフサイクル

- **いつ**：Octomindが使える関数の一覧を作り直すとき、およびローカルツールの振り分けや実行のとき。検出は`read_dir`とヘッダー解析で、キャッシュはありません。
- **どこ**：**セッションの現在の作業ディレクトリ**。つまり、Octomindを起動したディレクトリ、またはACPやWebSocketのクライアントが指定したディレクトリです。
- **常に有効**：すべてのロールのツール一覧に自動で追加します。追加する`[[mcp.servers]]`項目も`allowed_tools`フィルターもありません。例外は、読み取り専用のセッション、`tap create`で作ったロール、MCPサーバーのないロールで、これらにはローカルツールがありません。
- **名前の衝突**：ローカルツールがロールのサーバーのツールと同名の場合、セッション開始は`Duplicate tool names`で失敗し、両方の出どころを示します。スクリプトの名前を変えてください。セッション中に追加したツールと同名なら、追加したツールが勝ちます。スクリプトを`shell`と名付けても、`shell`を誤って乗っ取ることはできません。
- **即時反映**：編集して保存すれば、実行時にスクリプトを読み直し、次の関数一覧の再構築で新しいスキーマを公開します。セッションの再起動は不要です。

## エラーと特殊な場合

| 症状 | 原因 | 対処 |
|---|---|---|
| `/mcp`の`local`サーバーにツールが出ない | 実行可能でない(Unix) | `chmod +x .agents/tools/<name>` |
| `/mcp`の`local`サーバーにツールが出ない | ヘッダーに`@description`がない | 行を追加。debugログに`parse … failed: missing @description`が出ます |
| `/mcp`の`local`サーバーにツールが出ない | ファイル名に`.`がある(例：`mytool.sh`)、または`-`/`.`で始まる | 拡張子と先頭の記号を外して`mytool`にする |
| 出力に置換文字が出る | バイナリや非UTF-8のstdoutは損失ありで復号される | UTF-8のテキストを返す。JSONは任意 |
| ツールがタイムアウトする | 入力の送信と出力待ちが300秒で打ち切り。ローカルツールでは変更不可 | スクリプトを速くするか、複数の呼び出しに分ける |
| パラメーターの値がおかしい | スクリプトが存在や型を検証せずに仮定している | スキーマの必須項目に印を付け、スクリプトで入力を検証する |

300秒のタイマーはstdinの書き込みと出力の待機を対象とし、起動の再試行は含みません。呼び出しが終了、タイムアウト、キャンセルされると、Octomindはスクリプトと、そのスクリプトが起動したプロセスを終了させます。スクリプトは範囲を限り、大きなJSONを受ける場合はstdinを読んでください。

検出で特定のファイルが読み飛ばされた理由を調べるには、設定の`log_level = "debug"`、セッションコマンド`/loglevel debug`、またはトレース設定でログレベルを上げます。`--log-level`は`octomind config`のもので、設定を保存します。

```text
/loglevel debug
/mcp full
/loglevel info
```

以降の起動でもdebugログを残すには：

```bash
octomind config --log-level debug
```

## セキュリティの注意

ローカルツールは**ディスク上の任意のコード**で、octomindと同じ権限で動きます。プロジェクトの作者が書いてリポジトリにコミットしたスクリプト向けです。`.agents/tools/`は`package.json`の`scripts:`や`Makefile`と同じように扱い、出どころを信頼してください。

ローカルツールを含む他者のプロジェクトをチェックアウトした場合は、モデルに呼ばせる前に監査してください。検出はスキーマを示すだけですが、選ばれたツールのスクリプトはOctomindのプロセス権限で実行されます。

## 比較

| 必要なこと | 使うもの |
|---|---|
| 分野の*指示*をコンテキストに入れる | [スキル](15-skills.ja.md) |
| プロジェクト固有の単発の*操作*(公開、lint、社内データの取得) | **ローカルツール** |
| スキーマ、プロンプト、複数ステップのロジックを持つ、プロジェクトをまたいで再利用するツール | MCPサーバーを持つtapを作る |
| 長時間動くプロセスが必要なツール | `[[mcp.servers]]`で設定する外部の`stdio`/`http` MCPサーバー |

## ソースの参照先

| 対象 | ソース |
|---------|--------|
| ヘッダー、スキーマ、検出、実行 | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| 登録とルーティング | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs)、[src/mcp/mod.rs](../../src/mcp/mod.rs) |
| 確認とログのコマンド | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs)、[src/commands/config.rs](../../src/commands/config.rs) |

## 関連項目

- [スキル](15-skills.ja.md)
- [MCPツール](07-mcp-tools.ja.md)
- [ガードレール](18-guardrails.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
