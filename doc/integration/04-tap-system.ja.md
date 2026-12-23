# Tapシステム：再利用できるAIエージェントを共有してインストールする

共有できるエージェントパッケージの仕組みであるtapで、再利用できるOctomindのエージェント、スキル、機能、ワークフロー、プラグインをインストールして作ります。このガイドは、tapの管理、マニフェストの設定、tapを開発するときに必要なキャッシュの動作を扱います。

## tapを管理する

### tapを一覧する

```bash
octomind tap
```

### tapを追加する

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

ローカルディレクトリはすでに存在する必要があります。シンボリックリンクの先が正しく解決されるよう、`./`か絶対パスを使ってください。

### tapを削除する

```bash
octomind untap myorg/my-agents
```

ローカルtapの削除は、登録とシンボリックリンクを消し、元のディレクトリは残します。GitHubのtapの削除はcloneをディスクに残します。どちらの操作も、別のエージェントマニフェストのキャッシュは消しません。

### 新しいtapを作る

```bash
octomind tap init myorg/my-agents --agent my-agents
```

既定tapの雛形(ローカルにダウンロードした組み込みtapの`scaffolds/tap/`)から、すぐ使えるtapを作ります。1つのコマンドで次を行います：

1. 雛形を`./octomind-my-agents/`(`--dir`で変更)に描画し、ファイルのパスと内容の`__TOKEN__`プレースホルダー(最初のエージェント名の`__AGENT_NAME__`など)を置換します。未解決のトークンが残ると描画は失敗し、空でない出力先は拒否します。

2. `scaffold.toml`の`[post_create] validate`で設定した任意のコマンドを`sh -c`で実行します。
3. Gitリポジトリを初期化します。
4. ディレクトリをローカルtapとして登録します。

`--agent`は最初のエージェント名で、既定はリポジトリ名です。名前は小文字の英字、数字、ハイフンで、英字で始まるため`:`を含みません。最初のエージェントは`agents/<name>/default.toml`に書き、タグは`<name>`です。その名前で起動します：

```bash
octomind run my-agents
```

出力先ディレクトリと最初のエージェントを同時に選ぶには：

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

公開するときは、自分のGitHubアカウント下のtap IDを使います。リモートのインストールは`octomind-<repo>`という名前のリポジトリを想定します。`myorg/my-agents`なら`myorg/octomind-my-agents`です。

### 組み込みのtap

既定のtap `muvon/tap`は常に**最後の優先順位のフォールバック**として存在します。初回の使用時に自動でcloneし、追加(`tap muvon/tap`は拒否)も削除(`untap muvon/tap`は拒否)もできません。

設定の`[registry]`節が、それと提供するリビジョンを指定します：

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

どちらのキーも設定から読み込みます。Octomindには組み込みのフォールバック値はありません。設定のアップグレード時にテンプレートから書き込まれます。`octomind tap`で追加したtapは既定ブランチに従います。

## tapの優先順位

キャッシュのないマニフェスト検索の優先順位は：

1. ユーザーが追加したtap(追加順)
2. 組み込みの既定tap(`muvon/tap`)

複数のtapが同じエージェント名を提供する場合、**最初に列挙されたtapが勝ち**、debugレベルのログを1行出します(`'…' found in multiple taps — using first match`)。スキルも先勝ちで検索します。マニフェスト内の修飾なしの機能参照は、まずエージェント自身のtapを試し、固定した参照とプロバイダーの上書きは、下で説明するとおり機能の検索をさらに制限します。

## tapの構成

tapは、次を含むGitリポジトリ(またはローカルディレクトリ)です：

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

`agents/`下の各ディレクトリは**namespace**です。その`default.toml`はnamespaceの**基本エージェント**で、タグは`<namespace>`です。他の`<variant>.toml`はすべて**バリアント**で、タグは`<namespace>:<variant>`です。タグ`<namespace>:default`は基本エージェントで、正規形は`<namespace>`です。namespaceはバリアントだけで`default.toml`がなくてもかまいません。`agents/<namespace>/skills/`下のスキルはそのnamespaceに属します。[スキル](#skills)を参照してください。

> tapを扱うときは2つの別のファイルが関わります。**ディスク上のtapリポジトリ**(上のツリー。`agents/`、`deps/`、`capabilities/`、`workflows/`、`plugins/`)と、**あなたの`config.toml`**(`[taps]`、`[capabilities]`、`[registry]`がある)です。下の各TOMLの断片は、どのファイルに属するかを示します。

## エージェントのマニフェスト

エージェントのマニフェストは、`agents/<namespace>/default.toml`(基本エージェント)と`agents/<namespace>/<variant>.toml`(バリアント)のTOMLファイルです。namespaceとバリアントは、それぞれ小文字の英字、数字、ハイフンで、英字で始まります。`agents/<namespace>/`下のシンボリックリンクはエージェントとして列挙しませんが、同じディレクトリのマニフェストを素のファイル名で指すもの(`chief.toml -> default.toml`)は**別名**です。tapは古いエージェント名をこうして使い続けられます。`<namespace>:chief`はリンク先のエージェントを起動し、古い名前で保存したセッションはそのエージェントとして再開し、infoレベルのログは`` `<tag>` is an alias of `<target>`; using `<target>` ``と示します。タグの補完とエージェント一覧は別名を除きます。ディレクトリの外を指すリンクは別名ではなく、同じ名前の実際のマニフェストは独立したエージェントで、転送されることはありません。`agents/`直下の`agents/<name>.toml`ファイルは、必要なパス`agents/<name>/default.toml`を示すエラーになります。バリアントは自分で完結するマニフェストで、基本エージェントから何も継承しません。発見には`# Title:`と`# Description:`のヘッダーコメントが必須で、`tap`ツールのエージェント照合に使われます(埋め込みの元データです)。`octomind run`のシェル補完には**使いません**。補完はファイル名だけからタグを導きます：

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

ロールの`name`は**常にタグから強制的に注入**します。エージェント名は最初の`[[roles]]`項目の`name`に書き込まれ、そこで宣言した値は上書きします。読みやすさのため`name`を宣言しますが、ファイル名のタグが正本です。マニフェストには、ロール、コマンド、MCPサーバーなど任意の設定の節を含められます。

`octomind run <tag>`はそのエージェントを起動します。`octomind run developer`は`agents/developer/default.toml`を、`octomind run acme:reviewer`は非公開tapの`agents/acme/reviewer.toml`を起動します。未知のバリアントは、そのnamespaceのエージェントを列挙するエラーになります。エージェントの専門性はスキルで、バリアントは例外です。[スキルかバリアントか](#skill-or-variant)を参照してください。

ロールが設定を管理するツール(`mcp` / `skill` / `capability`)を必要とする場合は、`server_refs`に`"runtime"`を含めます。`tap`、`schedule`、`monitor`には`"orchestration"`を含めます。計画はツールではなくプラグインが行い、`core`は圧縮のattentionかガバナンスが有効な場合の条件付きの`recall`にだけ必要です。

## スキルかバリアントか

エージェントは仕事の分野全体を担当し、自分で作業します。分野内の専門性(手順、形式、法域、プラットフォーム)は、エージェントのnamespaceのスキルです。これが既定で、コミュニティtap `muvon/tap`はこの作りです。34の基本エージェント、namespaceが持つ数百のスキル、バリアントはありません。

バリアント(`<namespace>:<variant>`)は例外です。非公開tap向けで、スキルでは仕事ができない場合にだけ使います。次の順に尋ねて選びます：

1. エージェントに、手順、形式、法域、プラットフォームの追加の指示が必要ですか。スキルを書きます。
2. 基本エージェントに加えるツールが必要ですか。frontmatterの`capabilities:`でそれを持ち込むスキルを書きます。
3. 独自のシステムプロンプトとアイデンティティ、独自の機能の集合(少ないか異なるツール)、独自のモデル、独自の安全ルールが必要ですか。バリアントを書きます。

バリアントは自分で完結するマニフェストなので、基本エージェントから繰り返す内容はすべて手で同期する必要があります。

## スキル

各tapのスキルは`agents/<namespace>/skills/<skill>/SKILL.md`にあります。所有者のnamespaceはそのパスから来て、基本エージェントとすべてのバリアントを含みます。Octomindは、古い最上位のtapの`skills/`ディレクトリと、tapスキルのfrontmatterの`domains:`を無視します。古いスキルはそれぞれ所有者のnamespaceの下に移してその項目を削除してください。別の機能の`domains`の制限は変わりません。

ルール、ワークフローのステップ、`OCTOMIND_SKILLS`、名前だけの読み込みは、所有者のnamespaceでだけtapスキルを有効にできます。手動の一覧はインストール済みの全tapのnamespaceを含みます。別のnamespaceから指示を借りるには、`/skill <namespace>/<name>`か同じ参照の`skill`ツールを使い、機能や検証器は有効にしません。そのツールが必要な作業は、専門エージェントを実行するか委任してください。[スキル](../usage/15-skills.ja.md)を参照してください。

スキルは**tap専用ではありません**。次の順で解決します(先勝ちで名前の重複を除く)。tap、次に`<workdir>/.agents/skills/`、次に`~/.agents/skills/`。次にAgent Pluginのスキル、続いてBesydrなどのプラグインが生成するスキルを検索します。後の供給元は、名前で見つかった作成済みのスキルを隠せません。tapの所有ルールは、これらの供給元を変えません。[Skills over MCP](../usage/07-mcp-tools.ja.md#skill--skill-management-from-taps)は別の仕組みで、`skill`ツールがtapのディレクトリではなく接続したサーバーから読み込みます。

スキルはfrontmatterで`capabilities: [...]`を宣言できます。完全な有効化はそのサーバーを読み込み、別namespaceからの手動の読み込みは読み込みません。スキルを忘れると、持っていたサーバー参照を解放します。注入済みの古い内容は次の圧縮で片付きます。

### スキルの構成

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### セッションでのスキルの使い方

MCPの`skill`呼び出しは次のJSON引数を使います。まずスキルを一覧してから、インストール済みの正確な名前(ここでは`code-review`)を使います：

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

作成の指示と完全な`SKILL.md`の例は[スキル](../usage/15-skills.ja.md)を参照してください。

有効化すると、スキルの指示と、スクリプト、参照、素材のリソース一覧をコンテキストに注入します。リソースのパスは絶対パスです。

## マニフェストのプレースホルダー

INPUTとENVのプレースホルダーは、依存スクリプトとMCPの初期化の前の[解決の処理](#from-the-cli)で解決します。CWDは後でプロンプトの描画時に解決します。置換したくない文字は波括弧を二重にしてエスケープします(`{{{{INPUT:KEY}}}}`)。

- **`{{INPUT:KEY}}`** — 永続の値の保管庫。ユーザーに**一度だけ**尋ね、データルート下の`inputs.toml`に保存して、以降の実行で再利用します。一度だけ入力したい認証情報やIDに使います。(非対話の解決の範囲は、値がないと失敗します。セッションのプロセス内で提供するtap実行はその範囲で、単独で起動した`octomind acp`プロセスは違います。無人で実行する前に入力を用意してください。)

- **`{{ENV:KEY}}`** — 環境変数。`KEY`が設定されていれば、空文字列でもそのまま使います。そうでなければユーザーに尋ね、値を現在のディレクトリの`./.env`に追記し(次の実行で自動読み込み)、現在のプロセスに設定します。

- **`{{CWD}}`** — 実行時の現在の作業ディレクトリ(ロールの`system`プロンプトなど、プロンプトのプレースホルダー層が解決)。

エージェントが`tap(action="run", prompt=…)`を呼ぶと、ランタイムはその呼び出し側が到達できるエージェントから対象を選びます：

- `orchestration`機能を持つ基本エージェントは、ヘッダーなしで自分のnamespaceのバリアントに到達します。
- 基本エージェントの`# Uses:`ヘッダーがエージェントを追加します。項目が`<namespace>`、`<namespace>:<variant>`、またはバリアントを含む他のすべてのエージェントを示す`*`のカンマ区切り一覧です。ヘッダーを持つエージェントは`orchestration`機能を宣言します。空の項目、エージェント自身の名前、存在しないエージェントは、エージェントの読み込み時にエラーになります。
- バリアントには`# Uses:`ヘッダーがなく(ランタイムは読まない)、自分のコピーにだけ到達します。
- ローカル設定のロールなど、tapエージェントでない呼び出し側は、インストール済みのすべてのエージェントに到達します。

```toml
# agents/assistant/default.toml
# Uses: *
```

コミュニティtapで`# Uses: *`を持つエージェントは`assistant`だけです。`orchestration`を持つ他のエージェントは、自分の仕事の一部を引き受けるエージェントを列挙します。現在の引き継ぎ先は、tapのチェックアウトで`grep -H '^# Uses:' agents/*/default.toml`を実行して確認してください。他のエージェントに到達しないエージェントも、`tap`で自分のコピーを起動できます([セッション内から](#from-within-a-session--the-tap-orchestration-tool)を参照)。

たとえば、保存したプロジェクトのラベルと、環境で与えるサービスURLをマニフェストで使います：

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

一度対話で実行して`PROJECT_LABEL`に答えます。既存の`.env`はCLIの起動時に読み込み、プロセスの環境値を上書きするので、`SERVICE_URL`を意図した値と一致させてください：

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## 依存関係(`[deps]`)

エージェントのマニフェスト(と機能のプロバイダーファイル)は、`[deps] require`で外部ツールの依存を宣言します：

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

各項目は`org/tool`の文字列で、`<tap_root>/deps/<org>/<tool>.sh`のスクリプトに対応します(例：`local/git` → `deps/local/git.sh`)。区切りのない名前は構文上は拒否されず、`deps/<name>.sh`に直接解決し、そのファイルがある場合にだけ動きます。スクリプトは：

- **エージェントのタグを解決するたび**(初回だけでなく)、`bash`で順に実行するので、**冪等**である必要があります。ツールがインストール済みならすぐ`0`で終了し、中止するなら0以外です。
- `{{INPUT}}`/`{{ENV}}`プレースホルダーの解決の**後**、MCP初期化の**前**に実行します。
- 実行の取り決め：stdinはnull、stdoutは抑制(Octomind用に予約)、stderrは取得して失敗時のエラーメッセージで報告します。終了コード`0`は正常、0以外はエラーで中止します。

`deps/local/git.sh`の依存確認スクリプトは、前提がないときに明確に失敗できます：

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## 機能

実行時に発見できる機能には、メタデータと少なくとも1つのプロバイダーファイルが必要です：

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml`は、すべてのプロバイダーファイルで共有するメタデータを持ちます：

| キー | 要件 | 動作 |
|-----|-------------|----------|
| `triggers` | 空でない配列 | 意味による自動有効化に使う語句。実行時の読み込みは欠如や空のtriggersを拒否。 |
| `domains` | 任意のnamespace配列。空は汎用 | 実行時の有効化には、実行中エージェントのnamespaceが列挙されている必要がある(`developer`と`developer:acme`には`developer`など)。 |

`domains`による制限は、実行時の自動有効化、`capability list`/`discover`/`enable`、`OCTOMIND_CAPABILITIES`に適用します。エージェントのマニフェスト内の静的な`capabilities = [...]`の展開はプロバイダーの配線を直接読み、このメタデータの制限は強制しません。各プロバイダーファイルは`[deps]`、`[roles.mcp]`の参照とツールフィルター、任意の`[[mcp.servers]]`定義を持ちます。

`capabilities/git-tools/config.toml`の場合：

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

先に作った`octomind-my-agents` tapの下に機能のファイルを保存し、依存の例の`deps/local/git.sh`スクリプトを残します。これらのメタデータのキーはOctomindの最上位の設定ではなくレジストリが解析します。既定のプロバイダーを作ります：

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

これは依存だけの機能です。有効化するとGitがインストールされていることを確認し、追加のMCPツールは公開しません。プロバイダーは、静的なマニフェスト展開のために、既存の設定済みサーバーをバインドもできます：

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

ここの`[roles.mcp]`はマニフェスト展開が消費するプロバイダーの断片で、ロールの宣言ではありません。エージェントのマニフェストでは明示的な`name`を持つ`[[roles]]`を保ってください。実行時の機能有効化には、具体的な`[[mcp.servers]]`の配線かインストールする依存が必要です。参照だけの断片は静的なマニフェスト展開向けです。

### 機能を参照する

機能の参照(エージェントマニフェストの`capabilities = [...]`、スキルfrontmatterの`capabilities: [...]`、`capability(action="enable", name="git-tools")`、`OCTOMIND_CAPABILITIES`)は、同じ3つの形を受け付けます：

- `git-tools` — tapを順に検索し、最初の一致が勝ちます(エージェントマニフェストは自分のtapを先に試す)。
- `octomind/git-tools` — 組み込みの基準tapだけを探し、その機能を提供していなければ失敗します。
- `myorg/git-tools` — 所有者が`myorg`の最初の接続tapに固定します。

サードパーティのtapが基準tapと同じ名前の機能を提供する場合、固定は重要です。修飾なしの参照は最初に列挙されたtapに解決します。固定した機能の`[deps]`スクリプトは、参照するエージェントではなく自分のtapに対して実行します。プロバイダーの上書き(下)と有効な機能のレジストリは修飾なしの名前をキーにするため、読み込み後の`myorg/git-tools`と`git-tools`は同じ機能です。

たとえば、ローカルtapの先の`agents/developer/default.toml`をこのマニフェストに置き換えます。機能の参照は、どのテーブル見出しよりも前の最上位に置きます：

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

実行時の有効化には、まず使える機能を一覧して正確な名前を選びます：

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

developerドメインのロールで起動時に要求するには：

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### プロバイダーの上書き

別のプロバイダーを選ぶには、まずそのファイルを作ります。この例は同じ依存確認を使います：

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

次に`config/config.toml`でそのプロバイダーを選びます：

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

これはtap内の`capabilities/git-tools/local.toml`を選びます。上書きがなければファイル名は`default.toml`です。

## モデルの上書き

設定で、特定のtapエージェントに優先するモデルを設定します：

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

キーはタグかnamespaceです。`"acme:reviewer"`はそのバリアントに、`"acme"`は基本エージェントと独自キーのないすべてのバリアントに適用し、完全なタグがnamespaceより優先します。エージェントの別名で書いたキーは、完全なタグの後、namespaceの前に適用します。

これは`octomind run my-agents`のメインのモデル名だけを置き換えます。他のパラメーターはロールが上書きしない限り`[model]`を継承します。明示的な実行時の項目が勝ち、次にマニフェストのロールプロファイル、次にtap名の対応、次に`[model]`です。

## tapエージェントを使う

### CLIから

名前でtapエージェントを実行します：

```bash
octomind run my-agents
```

これは上で作った最初のエージェントを使います。マシンにインストール済みのタグは次で発見します：

```bash
octomind complete run
```

引数なしの`octomind run`は設定の`default`(`assistant`)を起動します。設定がtapエージェントと同名のロールを定義していれば、そのロールが優先します。`octomind acp`と`/role`コマンドも同じです。`tap(action="run")`の`role`パラメーターは、インストール済みかセッション内非公開のtapロールを選び、ローカル設定のロールは選びません。どのtapにもない`:`つきのタグはエラーで、namespaceのエージェントを列挙するか、インストール済みのtapにないと伝えます。

セッション内非公開の専門エージェントを定義するには`tap(action="create")`を呼び、返されたロールのタグを実行します。専門エージェントは明示的に付与しない限りツールを持ちません。`tap(action="persist")`は承認プロンプトなしで個人tapに保存し、`tap(action="unpersist")`は削除します。[委任の例](../use-cases/05-multi-agent-delegation.ja.md)を参照してください。

読み取り専用セッションでエージェントを起動するには(ガードレールのhookなどユーザー設定のスクリプトは実行し、`/run`と`/workflow`は拒否する)、`--readonly`を追加します。[読み取り専用セッション](../usage/05-sessions.ja.md#read-only-sessions)を参照してください。

名前がtapエージェントに解決されると、Octomindは解決の処理全体を実行します：

1. tapから一致するエージェントマニフェストを**取得**する(先勝ち、ローカルにキャッシュ。[マニフェストのキャッシュ](#manifest-caching)を参照)

2. **機能を展開** — マニフェストで宣言した`capabilities = [...]`を解決してマージする([機能を参照する](#referencing-capabilities)を参照)。配線が未設定か空の`{{ENV:KEY}}`を参照する機能は、依存とサーバーごと飛ばす。自動有効化と同じ制限なので、エージェントはキーを尋ねずにそのツールなしで起動する。

3. **プレースホルダーを解決** — `{{INPUT:KEY}}`(一度尋ねてキャッシュ)と`{{ENV:KEY}}`(明示的な空文字列を含む環境値か、尋ねて`.env`に保存する値)を置換する([マニフェストのプレースホルダー](#manifest-placeholders)を参照)

4. **依存スクリプトを実行** — `[deps] require = [...]`のスクリプトをMCPの初期化前に実行する([依存関係](#dependencies-deps)を参照)

5. ロール名として**タグを注入**する(エージェント名がロールの`name`になる)
6. マニフェストを設定に**マージ**してセッションを開始する

マニフェストに不足の値があると、解決はセッション開始前にstderrで尋ねることがあります。ACPエージェントやtap実行を自動化する前に認証情報を与えてください。対話の認証情報の入力にstdinが使えるとは期待しないでください。

### セッション内から — `tap`オーケストレーションツール

実行中のセッション内では、モデルは`orchestration`組み込みサーバーの`tap`ツールで別のエージェントにタスクを渡せます。ランタイムはプロンプトをエージェントに照合します。モデルは`role`(エージェント名)で指定もできます。エージェントはこうして自分のコピーを起動でき(`role`に自分の名前、または他に到達できるエージェントがなければ`role`なし)、`readonly: true`は読み取り専用のコピーを起動します。

起動したエージェントは、octomindがシステムプロンプトに`<delegated_run>`節を追加するので、別のエージェントに報告することを知っています。実行中は誰も答えられないため、尋ねません。依頼を最も妥当に解釈して終え、前提を述べます。ユーザーの明示的な承諾が必要な手順(削除、デプロイ、送信、公開、支払い)は、依頼がその手順そのものを指定しない限り実行せず、最後のメッセージで報告します。最後のメッセージは結果を先に述べます。そのため依頼にはタスク、証拠、受け入れ確認を含め、「尋ねるな」や「完全な結果を返せ」の行は不要です。パイプ実行やJSONL実行(ワークフローのステップを含む)は、`<autonomy>`節で同じルールを受けます。

これらは別々のMCP呼び出しのJSON引数オブジェクトです：

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

下の説明用のIDの代わりに、`run`が返す実際の`id`を使います：

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

実行が停止か終了した後、同じ親セッション内で再開します：

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model`は任意で、ロールを変えずに子のモデルを上書きします。省くと新しい実行は設定モデルを、再開した実行は保存モデルを使います。

`effort`は任意で、子の推論の強さ(`none`、`low`、`medium`、`high`、`xhigh`、`max`)を上書きします。省くと新しい実行はロールの設定レベルを、再開した実行は開始時のレベルを使います。

`workdir`の既定は親セッションのディレクトリです。再開は元のロールと作業ディレクトリを再利用し、すでに実行中のジョブは拒否します。ジョブは親セッションで追跡するため、`list`は実行の一覧で、インストール済みロールのカタログではありません。

現在のセッションで意図に一致する機能を有効にするには、追加の`capability`アクションを使います：

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

各`run`は`tap-<role-with-dashes>-<word>-<word>`の形の実行IDを返します(例：`my-agents`なら`tap-my-agents-red-door`)。2つの実行が同じ語の組になることはなく、隣り合う実行はどちらの語も共有しません。そのIDで実行を`stop`するか、再開します(次の`run`で`session`に渡す)。

`role`がなければ、`run`はまず到達できるエージェントのヘッダーに、次にカタログ全体のヘッダーと所有スキルのメタデータの組み合わせに[依頼を照合](../usage/07-mcp-tools.ja.md#agent-matching)します。勝てるのは到達できるエージェントだけです。プラグインの判断は採点器を上書きできません。どちらの段階でも一致しなければ、`run`は何も起動せず、`No agent was matched to this task.`で始まり最も近い到達可能なヘッダーを示すエラーを返します。到達できる`role`を明示すると照合を飛ばします。照合にはローカル埋め込みモデルが必要です。実行は常にバックグラウンドで、返答は次のターンにユーザーメッセージとして届きます。完全なスキーマは[MCPツールの`tap`](../usage/07-mcp-tools.ja.md#tap-tool-run-agents-from-taps)を参照してください。

## よくある質問

| 症状 | 確認すること |
|---------|---------------|
| GitHubのcloneが失敗する | tapの`user/repo`は`user/octomind-repo`に対応する。そのリポジトリとGitの認証情報を確認する。 |
| ローカルの編集が反映されない | シンボリックリンクは即時だが、新しいマニフェストキャッシュが勝つ。タグのキャッシュファイルを確認する。 |
| 削除したtapのエージェントが解決される | tapの削除はキャッシュしたマニフェストを消さない。 |
| 発見がメタデータで失敗する | 最初のTOMLテーブルの前に、空でない`# Title:`と`# Description:`のヘッダーコメントを追加する。 |
| バックグラウンド実行が初期化前に待つ | ACPを使う前に、INPUTとENVの値を対話で用意する。 |
| 機能が使えない | 選んだプロバイダーファイル、正確な名前と接頭辞、実行時のドメインの制限を確認する。 |
| モデルの上書きが効かないように見える | ロールの明示的なモデル名と実行時の上書きは`[taps]`より優先する。 |

短命なキャッシュの実験には、`config/config.toml`に次を使います：

```toml
[registry]
cache_ttl_hours = 0
```

既存のファイルは、バックグラウンド更新の前に引き続き返します。ローカルで編集したマニフェスト1つを同期で読み直させるには、そのキャッシュのコピーだけを削除します：

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## 保存場所

以下のパスはすべてデータルート基準です。`OCTOMIND_DATA_DIR`が設定されていればそれ、なければmacOS/Linuxは`~/.local/share/octomind`、Windowsは`%LOCALAPPDATA%/octomind`です。tapの登録は`taps.toml`に保存し、`config/config.toml`の`[taps]`はレジストリの供給元一覧ではなくモデルの上書きです。tapは`taps/`にあります。`user/repo`という名前のtapは`taps/<user>/octomind-<repo>/`にあり、最初のパス要素はユーザー名で、すべてのリポジトリディレクトリは`octomind-`の接頭辞を持ちます：

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

GitHubのtapは`github.com/<user>/octomind-<repo>`からclone(リポジトリ名の`octomind-`接頭辞に注意)し、tapの全読み込み時に同期します。最大15分に1回、新しいoctomindバージョンの初回実行ではすぐです。頻繁に通る経路でのtapの検出は、同期せずにローカルにあるtapのデータを使います。ローカルtapはそのままのシンボリックリンクですが、エージェントの解決は引き続き下の別のマニフェストキャッシュを使います。既定の`muvon/tap`は初回の使用時に自動でcloneします。

GitHubのtapのcloneは読み取り専用のミラーです。同期のたびに上流の既定ブランチ(組み込みtapは`[registry] ref`)にリセットし、ローカルの編集、コミット、新しいファイルは捨てます。組み込みtapの同期が失敗すると、Octomindはstderrに1行(`Could not update tap …; the previous checkout is still in use`)を表示し、次の起動で再試行します。エージェントを調整するには、ローカルtapを使うか、tapのリポジトリにpushしてください。

同期はバックグラウンドで実行します。cloneにまだないエージェント名は、その実行が始めた同期を最長30秒待ってからもう一度検索するので、前回の同期の後に公開されたエージェントも最初の試行で解決します。

### マニフェストのキャッシュ

取得したエージェントマニフェストは、tapのリポジトリとは別に次にキャッシュします：

```text
agents/<tag>.<source>.toml
```

バリアントのタグの`:`は`_`と書くため、`acme:reviewer`は`agents/acme_reviewer.<source>.toml`にキャッシュします。`<source>`はマニフェストの取得元のtapで、組み込みtapは`[registry] ref`も持ち、英字、数字、`-`、`.`以外の文字は`_`と書きます。別のtapやrefからキャッシュしたマニフェストは別のファイルなので、`[registry] tap`や`ref`の変更で古いものが提供されることはありません。

キャッシュの寿命は設定の`[registry] cache_ttl_hours`(既定`24`)で制御します：

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

キャッシュしたマニフェストが**新しい**場合は直接使います。**古いがある**場合は、キャッシュのコピーをすぐ返してバックグラウンドで更新するため、編集は期限切れとバックグラウンド更新の成功まで見えないことがあります。tapの優先順位の変更や削除は、このタグをキーにするキャッシュを無効にしません。キャッシュがない場合、マニフェストはtapから同期で(先勝ちで)取得してキャッシュに書きます。

保存した`{{INPUT:KEY}}`の回答は、データルート下の`inputs.toml`にキャッシュと並んで置きます。

> `<name>@version`のタグは受け付けます(`@version`の部分は解析する)が、現在は使いません。バージョンの固定はまだ強制しません。

## 関連項目

- [tapの管理](../../src/agent/taps.rs)、[雛形](../../src/agent/tap_scaffold.rs)、[マニフェストの解決](../../src/agent/resolver.rs)。

- [レジストリと機能の解析](../../src/agent/registry.rs)、[入力の置換](../../src/agent/inputs.rs)、[依存スクリプト](../../src/agent/deps.rs)、[tapツール](../../src/mcp/orchestration/tap.rs)。

- [MCPツール](../usage/07-mcp-tools.ja.md) — tap、runtime、agentのツール引数。
- [スキル](../usage/15-skills.ja.md) — スキルの作成と有効化のルール。
- [ワークフロー](../usage/09-workflows.ja.md) — tapのワークフローファイルとCLIでの実行。
- [設定リファレンス](../reference/03-config-reference.ja.md) — ロールとモデルの設定。
- [ACPプロトコル](02-acp-protocol.ja.md) — セッションのプロセス内か子のstdioで、tap実行が使うプロトコル。
