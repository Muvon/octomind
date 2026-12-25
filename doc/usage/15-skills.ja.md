# エージェントスキル：自動で有効になるスキルと検証器

スキルを使うと、有効化のルールと任意の検証器を持つ再利用できる指示と補助資料を、Octomindのエージェントセッションに読み込めます。このガイドは、スキルの使い方とメタデータの書き方を扱います。

## 始める

プロジェクトのルートからプロジェクトのスキルを作り、自動有効化の対象に含まれるよう新しいセッションを開始します：

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

手動で有効にするか、`Review the current changes and report concrete findings.`のような新しい依頼を送ります：

```text
/skill
/skill project-review
```

`/skill project-review`をもう一度入力するとオフに切り替わります。このプロジェクトスキルの`domains:`と`rules:`は手動の有効化を制限しません。別のエージェントのtapスキルから指示を読み込むには、`namespace/name`の修飾参照を使います。

## スキルの仕組み

スキルは`SKILL.md`ファイル(frontmatterのメタデータと指示の本文)を含むディレクトリです。有効になると、指示の本文がセッションのコンテキストに注入され、AIに分野固有の知識を与えます。

> tapは初めてですか。スキルは主にtapで配布します。追加方法は[Tapシステム](../integration/04-tap-system.ja.md)を参照してください。たとえばtapのスキルを使えるようにする前に、`octomind tap myorg/my-skills ./my-skills`でローカルtapを登録します。

### スキルの場所

修飾なしの名前では、Octomindは次の順にスキルを検出し、frontmatterの`name`で**先勝ち**の重複排除をします：

1. **Tap**(最優先) — 現在のセッションのnamespaceの`<tap>/agents/<namespace>/skills/<name>/SKILL.md`
2. **プロジェクトの汎用ディレクトリ** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **グローバルの汎用ディレクトリ** — `~/.agents/skills/<name>/SKILL.md`
4. **エージェントプラグイン** — 検出したプラグインルート下のスキル(`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **プラグインが登録するスキル** — たとえば、Besydrプラグインが過去のセッションから生成するスキル。常に最も低い優先度

Octomindは起動時に、`~/.config/agents/skills/`に残っているスキルを`~/.agents/skills/`に移します。そこに同じ名前がすでにあるスキルは古いフォルダーに残し、衝突をログに記録します。

エージェントに専門性を持たせるには、新しいエージェントではなくスキルを追加します。バリアントは例外です([スキルかバリアントか](../integration/04-tap-system.ja.md#スキルかバリアントか)を参照)。
namespaceはtapの`agents/<namespace>/`ディレクトリです。基本エージェントのタグは`<namespace>`、バリアントは`<namespace>:<variant>`です。[Tapシステム](../integration/04-tap-system.ja.md#tapの構成)を参照してください。手動の一覧はインストール済みの全エージェントnamespaceのtapスキルを示します。現在のnamespaceのスキルは修飾なしの名前、別のnamespaceは`namespace/name`で指定します。namespaceをまたぐ読み込みは指示だけを注入します。スキルの機能は有効にせず、同梱リソースも公開せず、検証器も実行しません。タスクにそのツールが必要なら、持ち主を実行するか委任してください。namespaceの切り替えで、またいで読み込んだものは消えます。古い最上位の`<tap>/skills/`ディレクトリは検索しません。そのスキルは持ち主のnamespaceの下に移し、`domains:`を削除してください。

どちらの汎用ディレクトリのスキルパックもtapなしで動きます。プラグインのスキルは一覧と手動・環境変数の読み込みに対応しますが、自動有効化の対象は現在、tap、汎用ディレクトリ、プラグインが登録するスキルだけを調べます。[MCP経由のスキル](07-mcp-tools.ja.md#skill--tapのスキル管理)は`skill`ツールが別に検出し、読み込みには対話の承認が必要です。tapのnamespace所有は、ローカル、プラグイン、MCPのスキルには適用されません。

## 設定

同梱のテンプレートには、この`[skills]`セクションがあります。`activation_advice`以外の項目はすべて必須です。部分的な抜粋で設定を置き換えず、既存のセクションを編集してください：

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## スキルを有効にする

**1. 環境変数** — セッション開始時に事前に読み込みます：
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. 自動有効化** — frontmatterの宣言的な`rules:`が、プロジェクトとメッセージのコンテキストに一致します(例：`Cargo.toml`があり、ユーザーがRustに触れる)。tapのスキルでは、所有ディレクトリがルールの範囲をそのnamespaceに限定します。プロジェクトやグローバルのスキルが自動有効化の対象になるには、一致する`domains:`か`"*"`が必要です。ユーザーの入力による自動有効化は、有効なスキルを飛ばします。実行時の機能の意図の経路もスキルのルールを評価できます。

**3. 手動** — `/skill`コマンドか`skill` MCPツールで：
```text
/skill project-review
```

AI向けの`skill` MCPツールでは、手動の有効化に次の引数オブジェクトを使います：

```json
{"action":"use","name":"project-review"}
```

**4. ワークフローのステップ** — `role = "developer"`のステップに`skills = ["spec-authoring"]`を設定すると、そのnamespaceのtapスキルを事前に読み込みます。ワークフローのステップは別のnamespaceのtapスキルを読み込めません。

### スキルのディレクトリ構成

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

スキルが有効になると、`scripts/`、`references/`、`assets/`の直下のファイル(入れ子は含まない)が、注入するスキルブロックに追加する`## Skill Resources`節に絶対パス付きで一覧されます。AIは必要に応じて`shell`/`view`で開けます。

## SKILL.mdの形式

### Frontmatter

この例はプロジェクトかグローバルの`.agents/skills/`ディレクトリのスキル向けです。tapのスキルでは`domains:`を省きます。

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

Octomindの解析器が読むのは次のキーだけです：`name`、`description`、`compatibility`、`license`、`allowed-tools`、`capabilities`、`domains`、`rules`。他のキー(AgentSkills仕様の`title`を含む)は、警告なしに無視されます。追加しても何も起きません。スキルは **`name`と`description`の両方がある**場合にだけ読み込み、どちらかがなければ丸ごと飛ばします。

| 項目 | 必須 | 説明 |
|-------|----------|-------------|
| `name` | はい | 慣例として小文字とハイフンの名前。スキルの識別子に使う。名前で有効化するにはディレクトリ名と一致が必要(`use`/`forget`/自動有効化は`skills/<name>/`を調べ、frontmatterの`name`の一致を確認)。tapのスキルは`/skill`と`skill`の一覧に出るにもこの一致が必要。 |
| `description` | はい | スキルの内容と使う場面。 |
| `capabilities` | いいえ | スキル有効化時に自動で読み込む機能。空白区切りか`["git", "memory"]`。 |
| `domains` | いいえ | プロジェクトやグローバルの自動有効化のnamespace。`:<variant>`を除いたエージェントタグ。tapのスキルはこの項目を無視し、所有ディレクトリが正。 |
| `allowed-tools` | いいえ | 想定するツール名(空白区切り)で、権限の付与ではない。MCPの`skill`の一覧と使用の結果は不足ツールを警告する。スラッシュコマンドの一覧はその警告を出さない。 |
| `license` | いいえ | ライセンス名(例：`Apache-2.0`)。 |
| `compatibility` | いいえ | 自由形式の環境要件(MCPのスキル一覧に表示)。 |
| `rules` | いいえ | 宣言的な有効化ルール。各`- `行はOR群、行内の空白区切りの条件はAND。空なら宣言的な一致なし。 |

解析器は汎用のYAML読み込みではなく、行単位の小さなfrontmatter読み取りです。メタデータは1行に保ち、`domains`と`capabilities`には空白区切りかインライン配列を使ってください。値の行内コメントは避けてください。`domains: developer # review`は余分なdomainのトークンを含みます。未知のキーは無視します。nameとdescriptionの長さや命名規則は検証しません。

### 本文

frontmatterの後の本文が指示です(上の完全な`project-review`の例を参照)。行動は具体的にし、長い補足は`references/`に置いてエージェントが必要なときに読めるようにします。

## 宣言的な有効化ルール

SKILL.mdのfrontmatterの`rules:`は、スキルをいつ自動で有効にするかを定義します。ルールは、十分な意図を持つ新しいユーザーメッセージ(下の[有効化の条件](#有効化の条件)を参照)ごとに、プロセス内で評価します(スクリプトは起動しません)。

### 論理

- 各`- `行は**OR群**で、**いずれか**の群が一致すればスキルが有効になります。
- 行内の空白区切りの条件は**AND**で、群が有効になるには**すべて**一致する必要があります。
- `rules:`が空か省略なら、宣言的な一致はありません。

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### 条件の種類

| 条件 | 構文 | 説明 |
|-------|--------|-------------|
| `file` | `file(pattern)` | 作業ディレクトリにファイルかglobが存在。例：`file(Cargo.toml)`、`file(*.go)` |
| `content` | `content(word)` | ユーザーメッセージに対する大文字小文字を区別しない単語境界の一致。例：`content(rust)`は"rust"に一致し"thrust"には一致しない |
| `grep` | `grep(pattern)`か`grep(pattern, glob)` | 作業ディレクトリのファイル内容を検索(.gitignoreを尊重)。`/`を含むglobは作業ディレクトリからのパス、含まないglobはファイル名に一致。例：`grep(fn main)`、`grep(fn main, *.rs)`、`grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)`か`env(VAR=val)` | 環境変数が設定されて空でない、または特定の値に等しい。例：`env(CI)`、`env(CI=true)` |
| `match` | `match(regex)` | ユーザーメッセージの内容への正規表現の一致。例：`match(\brust\b)` |
| `bin` | `bin(name)` | プラットフォームの検索規則でPATH上に実行ファイルがある。例：`bin(cargo)`、`bin(node)` |
| `session` | `session(pattern)` | 現在のセッション名への大文字小文字を区別しない部分一致。例：`session(octomind)`は"260421-octomind-a1b2"に一致 |
| `workdir` | `workdir(pattern)` | 作業ディレクトリのパスへの大文字小文字を区別しない部分一致。例：`workdir(rust)`は"/home/dev/rust-project"に一致 |
| `semantic` | `semantic(phrase)`か`semantic(phrase, threshold)` | `phrase`とユーザーメッセージのローカル埋め込みのcosine一致(`muvon/octomind-embed`)。cosineが閾値(既定`0.68`)以上で成立。例：`semantic(deploying to production)`は、計算したスコアが閾値に達すれば言い換えにも一致 |

### 評価のコンテキスト

- **`file`**、**`grep`**、**`workdir`** — プロジェクトの作業ディレクトリに対して評価。
- **`content`**、**`match`**、**`semantic`** — ユーザーメッセージの文章に対して評価。
- **`env`** — 環境変数に対して評価。
- **`bin`** — システムのPATHに対して評価。
- **`session`** — 現在のセッション名に対して評価。
- 有効なスキルは飛ばします。

### 有効化の条件

自動有効化は一部のメッセージを飛ばします。たまたま含まれた語で、不要なMCPサーバーが起動しないようにするためです：

- **意図の条件** — ユーザーメッセージは(XMLを除いた後)**空白以外が8文字以上**必要です。`try`、`ok`、`do it`、`fix bug`のような短い返事は、スキルや機能の自動有効化を起こしません。
- **XMLブロックの除去** — `content`/`match`/`semantic`の評価前に、`<tag>...</tag>`ブロック(注入した`<skill>`の内容、`<validation>`のフィードバック、貼り付けたログ、systemタグ)を除くため、注入されたコンテキストで誤検知しません。
- **semanticは僅差なら見送る** — 一致するすべてのルール群が`semantic(...)`条件を含む場合、対象全体で次点の意味検索の候補をcosineで**0.05**以上上回る必要があります。2つのスキルが僅差なら**どちらも**有効になりません。semantic条件のない群が一致すればこの差の条件は適用されません。semanticの群に`file(...)`を足しても迂回しません。埋め込みモデルが準備できていなければ`semantic`は`false`です。

### ドメインの範囲

プロジェクトとグローバルのスキルは、`domains:`でルールを評価するnamespaceを限定します：

```yaml
domains: developer devops
```

- 照合にはロールタグのnamespaceを使います。`developer`と`developer:acme`はどちらも`domains: developer`に一致します。`domains: "*"`はすべてのnamespaceに一致します。
- `domains:`を省いたプロジェクトやグローバルのスキルは自動有効化の対象外ですが、手動の有効化や明示的な事前読み込みは可能です。
- tapのスキルは、自動有効化と事前読み込みの範囲を`agents/<namespace>/skills/`から決めます。tapのスキルの`domains:`項目はその範囲を変えません。namespaceをまたぐ修飾参照は手動の読み込み専用です。

## 環境変数：OCTOMIND_SKILLS

セッション開始時にスキルを事前に読み込みます。値はカンマ区切りの正確なスキル名です：

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- 起動時に読み込み、環境変数による読み込みとして記録します。成功した`/done`の圧縮はその注入ブロックを省き、自動圧縮は有効なスキルブロックを保ちます
- 環境変数で読み込んだスキルには宣言的ルールを評価しません
- 修飾なしの名前を使います。tapのスキルは現在のnamespaceだけが対象です。プロジェクト、グローバル、その他のtap以外は通常の検索の優先順位です。
- 未知のスキル名は警告して飛ばします
- `OCTOMIND_SKILLS`には別名、部分一致、glob、意味検索を適用しません
- 有効なスキルは再注入しません

## 検証スクリプト

スキルのディレクトリ直下の`validate`という名前の任意の実行可能スクリプト(tapのスキルなら`<tap>/agents/<namespace>/skills/<name>/validate`)は、アシスタントの応答を確認します。自動検証は現在tapのディレクトリだけを検索します。汎用ディレクトリやプラグインの検証器はこの経路では実行せず、namespaceをまたぐ手動の読み込みは検証器を登録しません。使うには`[skills].auto_validation`を有効にします。

**プロトコル：**

- 最後のアシスタントメッセージ(ターンの終わり)だけに実行します
- Unixではスクリプトが実行可能である必要があります。WindowsはGit Bashを通します
- `argv[1]` = `"assistant"`(常に。スクリプトはアシスタントの応答を受け取る)
- `stdin` = アシスタントメッセージの内容
- プロジェクトの作業ディレクトリで実行します
- **終了コード0** = 出力は有効(スキルごとの再試行回数もリセット)
- **失敗**(再試行とLLMへのフィードバック)には、**0以外の終了と空でない取得出力の両方**が必要です。取得出力はstderr、stderrが空ならstdoutです。stderrもstdoutも出さない0以外の終了は**フィードバックを生まず**、再試行回数も増えません。何も出さない`exit 1`でモデルが修正されると考えないでください。

たとえば、前の`project-review`スキルをローカルtapの`developer` namespaceにコピーし、この検証器を追加します。応答が検証の限界を述べているかを確認し、失敗時は対処できるフィードバックを出します：

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

既存の設定で検証を有効にして、新しいセッションを開始します：

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

モデルは問題を直すためのターンをもう1回得ます。再試行は`[skills]`設定の`max_retries`で上限が決まります。

## 機能の自動読み込み

スキルが、インストール済みのtapの機能名を宣言する場合、たとえば：

```yaml
capabilities: git memory
```

有効化すると次を行います：

1. 指定した機能と選んだプロバイダーファイルをtapから解決します。
2. 必須の環境変数がない機能は飛ばしますが、スキルの本文は有効になります。
3. サーバーではなくコマンドを持つ機能は、`capability enable`と同じくインストールスクリプトを実行します。失敗した場合、スキルはその機能なしで有効になり、結果にそう表示します。
4. 背後のサーバーを、各機能が許可するツールだけで有効にし、スキルが読み込んだサーバーを後で解放できるよう記録します。2つの機能が共有するサーバーは、公開中のツールを保ち、次の機能が許可するツールを追加します。
5. ロールがすでに動かすサーバーでは、ロール自身のツール一覧が隠していても、スキルが有効な間は機能が許可するツールを使えるようにします。正確な`server:tool`の組を付与するマニフェストのロールには何も追加しません。

スキルを忘れると、そのサーバー参照を減らし、ロールのサーバーに付与したツールを、別の有効な機能やスキルがまだ付与するものを除いて取り除きます。共有サーバーは、追跡中の最後の参照が解放されると無効化・削除します。これは機能ツールのdirectモードのLRUとは別で、ドメインの条件も適用されません。プラグインのスキルは、プラグインの`mcp.json`のサーバーも読み込めます。

これらのプロバイダーファイルを持つ`memory`/`codesearch`機能がインストール済みなら、設定でプロバイダーを上書きします：

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

機能のメタデータ、意味にもとづくルーティング、tap修飾の参照、`OCTOMIND_CAPABILITIES`は[トークン効率](16-token-efficiency.ja.md)を参照してください。

## /skillコマンド

セッション中にスキルを一覧表示し、対話で切り替えます：

| コマンド | 効果 |
|---------|--------|
| `/skill` | 有効なスキルを先に、次にアルファベット順で表示。1ページ15件 |
| `/skill 2` | 2ページ目があれば表示 |
| `/skill *review*` | 大文字小文字を区別しない`*`パターンで名前と説明を絞り込む |
| `/skill *review* 2` | 絞り込んだ一覧の2ページ目を表示 |
| `/skill project-review` | 正確なスキル名を切り替える |
| `/skill developer/spec-authoring` | `developer`の外からそのtapスキルの指示を切り替える |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

`/skill `の後はTab補完が修飾なしの名前と修飾したtap参照を提案します。

### `skill` MCPツール

AI向けの`skill`ツールは`list`、`use`、`forget`の3つのアクションを公開します。`list`は、ページ分け用の任意の`pattern`(名前と説明の部分一致)、`offset`、`limit`(既定`20`)を受け付けます。`skill`ツールに次の引数オブジェクトのどれかを渡します：

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## 作成時の確認項目

同梱のlintツールはありません。スキルを作るときは手で確認してください：

- `SKILL.md`に`name`と`description`の両方を持つ正しいfrontmatterがある(どちらかがないとスキルは黙って除外される)。
- frontmatterの`name`がスキルのディレクトリ名と一致する(`use`/`forget`/自動有効化に必要)。
- `validate`スクリプトを含める場合は実行可能にする(`chmod +x`)。実行できないスクリプトはターン終了時に起動に失敗する。
- モデルを修正させる`validate`スクリプトは、0以外で終了し、**かつ**stderrかstdoutに書き出す必要がある。何も出さない`exit 1`はフィードバックを生まない。

## よくある質問

**ルールが有効にならないのはなぜですか。** スキルが対応する自動の場所にあり、名前がディレクトリと一致することを確認してください。tapのスキルは`agents/<namespace>/skills/`とセッションのnamespaceを照らします。プロジェクトやグローバルのスキルは、`domains:`にnamespaceか`*`があることを確認します。スキルを追加したら再起動し、空白以外が8文字以上の依頼を送ってください。手動の読み込みは`/skill project-review`で別に確認できます。

**検証が実行されないのはなぜですか。** 既定で無効で、実行側はtapだけを検索します。Unixでは実行ビットを確認してください。`validation_timeout = 0`は現在の実装では無制限ではなく1時間です。タイムアウトと起動エラーはdebugログに記録され、モデルの修正フィードバックは生みません。

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**有効化後にツールがないのはなぜですか。** `allowed-tools`はツールをインストールも認可もしません。機能の読み込みは、失敗や必須の環境変数の不足で飛ばされても、スキルの本文は有効になります。AI向けの`skill`の一覧・使用の結果と、インストール済みの機能設定を確認してください。

## ソースの参照先

| 対象 | ソース |
|---------|--------|
| メタデータ、検出、ツールのアクション | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| 有効化、環境変数の読み込み、検証器 | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| スラッシュコマンド | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| 既定と設定 | [config-templates/default.toml](../../config-templates/default.toml)、[src/config/mod.rs](../../src/config/mod.rs) |
| 圧縮の境界 | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## 関連項目

- [Tapシステム](../integration/04-tap-system.ja.md)
- [MCPツール](07-mcp-tools.ja.md)
- [セッションをまたぐ学習](13-learning.ja.md)
- [トークン効率](16-token-efficiency.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
