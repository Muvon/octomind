# CLI 参考：Octomind 命令、参数与选项

你可以在 shell 中启动会话、配置 Octomind 并自动化工作流。本参考涵盖每一个命令、标志和参数，隐藏的部分也包括在内。

## 语法

```bash
octomind [COMMAND]
octomind COMMAND --help
```

多数选项放在子命令之后。全局 `-c/--config` 选项可出现在子命令前后；除非另有说明，布尔开关默认 `false`，可选值默认未设置，
可重复选项默认空列表。

子命令可省略。单独的 `octomind` 等同于用配置的默认标签执行 `octomind run`。

| 命令 | 用途 |
|---------|---------|
| `run` | 启动交互或非交互 AI 会话（主命令）。 |
| `login` | 登录 Octomind 账户或 ChatGPT 订阅。 |
| `configure` | 交互式选择提供商、凭据以及主模型和压缩模型。 |
| `server` | 为远程会话启动 WebSocket 服务器。见 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。 |
| `acp` | 作为 Agent Client Protocol 智能体经 stdio 运行，用于编辑器集成。见 [ACP 协议](../integration/02-acp-protocol.zh-cn.md)。 |
| `config` | 创建、校验、显示或升级配置。见[配置参考](03-config-reference.zh-cn.md)。 |
| `tap` | 添加注册表 tap（智能体来源）、列出生效 tap，或用 `tap init` 生成新 tap 脚手架。 |
| `untap` | 移除之前添加的 tap。 |
| `vars` | 显示占位变量及其解析值。 |
| `send` | 向运行中的具名会话注入消息。 |
| `workflow` | 列出 tap 工作流，或按名称/本地 TOML 文件运行一个。见[工作流](../usage/09-workflows.zh-cn.md)。 |
| `completion` | 生成 shell 补全脚本。 |
| `complete` | 隐藏：打印缓存的补全候选。 |
| `help [COMMAND]...` | Clap 生成的帮助，含 `help tap init` 之类的嵌套命令。 |

### 全局配置覆盖

用 `-c/--config KEY=VALUE` 为一次调用覆盖现有配置值。`KEY` 是点分路径，该选项可重复。值尽可能按 TOML 值解析，否则按字符串处理。
未知的键以及穿过数组的路径都会报错，数组下标也不受支持。覆盖值不会保存到配置文件中，也不能与 `config` 或 `configure` 子命令组合。

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

全局配置文件在 macOS 和 Linux 上位于 `~/.local/share/octomind/config/config.toml`（Windows 上为
`%LOCALAPPDATA%\octomind\config\config.toml`）。用 `OCTOMIND_CONFIG_PATH` 覆盖加载路径，或用
`OCTOMIND_DATA_DIR` 迁移数据树。加载和保存如何使用这些路径，见[环境变量](04-environment-variables.zh-cn.md)。

### 配置重载（Unix）

在 Unix 上，确认运行中的进程是 Octomind 0.80.2 或更高版本；更旧版本可能在收到 SIGHUP 时终止。
保存配置后，对运行中的 `octomind run`、`octomind acp` 或 `octomind server` 执行 `kill -HUP <pid>`。
同一进程继续运行，进行中的回合保持原配置。已接受的改动适用于新会话和下一回合；被拒绝的改动保留上次接受的配置。Windows 不支持该信号。
需要重启的设置见[配置重载](../usage/03-configuration.zh-cn.md#重新加载正在运行的进程unix)。

### TAG 解析

`run`、`server` 和 `acp` 接受可选的 `TAG`：

- **角色名** — 对照配置中的 `[[roles]]` 匹配。与 tap 智能体同名的角色优先于 tap 智能体。
- **tap 智能体名**（如 `developer`）— 经已安装的 [tap](../integration/04-tap-system.zh-cn.md) 解析；命名空间 `<name>`
  的基础智能体是某 tap 的 `agents/<name>/default.toml` 文件。`acp` 和 `/role` 命令同理。`tap` 工具的
  `role` 参数只能指向 tap 智能体，因此在那里配置角色永远不会优先。
- **变体** `<namespace>:<variant>`（如 `acme:reviewer`）— 私有 tap 的 `agents/<namespace>/<variant>.toml`
  文件。`<namespace>:default` 即基础智能体 `<namespace>`。如果任何 tap 都没有某个变体，就会报错，并列出该命名空间下的智能体。
  变体是例外；专长应做成技能（[技能还是变体](../integration/04-tap-system.zh-cn.md#技能还是变体)）。
- 省略 — 使用配置中的 `default` 标签。

模型解析优先级从高到低：显式运行时覆盖 > 角色配置档 > tap 名称映射 > 必需的主 `[model]`。

只有 `run` 和 `workflow` 接受 `--format`。两者只接受 `plain` 或 `jsonl`；clap 拒绝任何其他值。

## `octomind configure`

该命令打开一个界面，先列出 Octomind hub（推荐），再列出所有受支持的提供商，最后是 "Skip for now"。输入文字可以过滤列表，按 Enter 选择，按 Esc 等同于 Skip。
hub 设置复用 `octomind login`，把主模型和压缩模型都设为 `octohub:auto`。已有密钥的提供商列在最前。直连提供商时，设置会以隐藏输入提示其密钥及其他缺失的必需变量
（空输入会再问），然后提供可过滤模型列表，带 "other" 行用于输入模型 ID。OpenRouter 和 Ollama Cloud 的列表从其公开模型目录获取；
如果获取失败，就需要你自己输入 ID。主模型之后，设置会问 `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`；
按 Enter 会让两者使用同一个模型，输入 `n` 则打开压缩模型选择器。

```bash
octomind configure
```

在所选的配置文件中，只有 `[model].name` 和 `[compression.model].name` 会被修改，注释和其他设置保持不变。新建的配置使用内嵌模板。
凭据写入用户级 `<data-dir>/config/.env`，Unix 上仅所有者可读写，绝不写入 `config.toml`。选择 Skip 不会改动现有配置；首次运行时则会写入默认模板。
最后的摘要会显示每个模型、提供商，以及对应的密钥是否存在。

负责检查智能体工作的程序 Besydr 使用自己的两个模型，默认是 `octohub:auto`，需要 hub。仅当你选择了自己的提供商且已安装 Besydr 时，设置向导才会介绍 Besydr、显示 `besydr config --check` 的输出行，并询问 `Set up Besydr's models now? [y/N]`；`y` 运行 `besydr configure`，按 Enter 跳过。选择 hub 或 Skip 不会询问。当配置中有已启用的 `besydr` 插件时，摘要里会有一行 `besydr`：`on` 并附模型、`off` 并附原因、`not installed yet`，检查失败时为 `unknown`。
之后如需修改，可以再次运行 `octomind configure`，用 `/model provider:model` 只更改某个会话，
或者编辑摘要中显示的配置文件路径。

首次交互启动 `octomind` 或 `octomind run` 且缺少配置时，也会在创建前运行该界面。stdin 和 stdout 都必须是终端，且未设
`--format` 或 `--daemon`。其他命令和非交互运行保持现有的默认配置行为，不提示。显式 `configure` 要求两个终端；
自动化请用 `octomind config --model provider:model` 并编辑 `config.toml`。

## `octomind login`

登录 Octomind hub：你在浏览器中确认验证码，Octomind 把你的 hub 密钥保存到它的 `.env` 文件。

| 标志 | 说明 |
|------|-------------|
| `--force` | 即使本机已有账户会话也重新登录。 |
| `--no-browser` | 打印确认 URL 而不尝试打开。 |

```bash
octomind login
octomind login --force --no-browser
```

用 `octomind login chatgpt` 以 ChatGPT 账户登录。带 `chatgpt:` 前缀的模型使用已登录账户的 ChatGPT 套餐：

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

加上 `--force` 可以重新登录，加上 `--no-browser` 则只打印授权 URL 而不打开浏览器。关于 `chatgpt:` 前缀，请参见
[提供商参考](../usage/04-providers.zh-cn.md#提供商参考)。

## `octomind config [OPTIONS]`

创建、校验、显示或升级配置。不带任何标志时，如果还没有配置就创建一份默认配置；否则该命令本身什么都不改。

Octomind 在运行子命令之前先加载配置，所以即使是 `--show` 或 `--validate` 也可能创建或迁移配置。

**修改类标志**（应用改动后保存到加载的配置路径）：

| 标志 | 说明 |
|------|-------------|
| `--model MODEL` | 设置根级模型（`provider:model` 格式）。 |
| `--log-level <none\|info\|debug>` | 设置日志级别（不区分大小写）；其他值报错。 |
| `--mcp-providers <a,b,c>` | **替换** MCP 服务器列表：清除所有已配置服务器，再把列出的每个名称作为 `builtin` 服务器添加（超时 30 秒）。 |
| `--mcp-server <name,key=value,...>` | 添加或更新一个 MCP 服务器。见下面的 [`--mcp-server` 格式细节](01-cli-reference.zh-cn.md)。 |
| `--system TEXT` | 写入/重置旧的根级 `system` 字段。当前会话提示词来自 `[[roles]].system`，建议改为编辑角色。 |
| `--markdown-enable BOOL` | 启用或禁用 markdown 渲染。 |
| `--markdown-theme THEME` | 设置 markdown 主题（必须是 `--list-themes` 列出的之一）。 |

**查看 / 维护标志：**

| 标志 | 说明 |
|------|-------------|
| `--show` | 显示节选摘要（模型、日志、渲染、角色、凭据和 MCP），不是完整 TOML 转储。 |
| `--validate` | 校验配置而不做改动。 |
| `--list-themes` | 列出可用 markdown 主题。 |
| `--upgrade` | 需要迁移时升级并重写标准配置文件。 |

**关于 `--api-key`**：解析器接受 `--api-key provider:key` 参数，但在运行时，执行修改的代码路径会拒绝它——出于安全原因，API 密钥永远不能存入配置文件。
请改为设置提供商的环境变量；[环境变量](04-environment-variables.zh-cn.md)列出了凭据变量并给出示例。

`--list-themes`、`--show`、`--validate` 和 `--upgrade` 必须单独使用：如果把它们互相组合，或与修改类标志（含 `--api-key`）组合，会被当作用法错误拒绝。
带值选项接受一个值。`--markdown-enable` 需要 `true` 或 `false`；`--system default` 清除旧提示词。

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` 没有短标志，接受一个字符串；请改用环境凭据。

### `--mcp-server` 格式

`--mcp-server name,key=value,...` — 以逗号分隔的第一项是服务器名称，其余各项是 `key=value` 键值对：

| 键 | 含义 |
|-----|---------|
| `type` | `http`、`stdio` 或 `builtin`（默认 `http`）。 |
| `url` | 端点 URL — `http` **必填**。 |
| `command` | 要启动的可执行文件 — `stdio` **必填**。 |
| `args` | `stdio` 命令的空格分隔参数。 |
| `timeout` / `timeout_seconds` | 单次操作超时秒数（默认 `30`）；工具调用的进度消息会重置空闲截止时间；用户回答 MCP elicitation 期间，计时暂停。 |

名称不能为空，每个选项必须含 `=`。只以第一个 `=` 分割键和值，所以 `url=http://localhost:9000/mcp?mode=read` 和
`args=--mode=read` 的值保持完整。格式错误的输入会被报告，并且不会保存任何内容。

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**示例：**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

启动交互或非交互 AI 会话。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `TAG` | | 角色名或 tap 智能体标签（如 `developer`，或私有 tap 中变体 `acme:reviewer`）。省略时使用配置中的 `default`（`assistant`）。 |
| `--name NAME` | `-n` | 创建具名会话，已存在则恢复。 |
| `--resume [SESSION]` | `-r` | 按名称恢复；交互 TTY 中单独 `--resume` 打开近期会话选择器 |
| `--resume-recent` | | 恢复当前目录最近的会话 |
| `--format FORMAT` | | 输出模式：仅 `plain` 或 `jsonl`；其他值会被拒绝。默认不设置，此时按 `plain` 处理。 |
| `--model MODEL` | `-m` | 覆盖模型（`provider:model` 格式） |
| `--readonly` | | 启动只读会话：只有 MCP `readOnlyHint` 注解为 true 的工具才会提供给模型并允许运行。没有该提示的工具视为可修改数据；shell 执行器声明了 `readOnlyHint: false`，所以会话中没有 shell。会话不能委派任务，`/run` 和 `/workflow` 会被拒绝。该模式在整个会话期间有效，恢复会话时无论是否带此标志都会沿用；如果在恢复一个可写会话时加上 `--readonly`，该会话从此变为只读。在代码模式下，工具目录只列出只读工具。此限制只针对模型可调用的工具；你自己配置的脚本（技能的 `validate` 脚本、护栏脚本、钩子）仍会运行。 |
| `--daemon` | | 为注入消息保持会话存活。无界面使用时配 `--format jsonl`；TTY 使用时仍可交互。 |
| `--sandbox` | | 把文件系统写入限制在工作目录。见[沙箱](#沙箱)。 |
| `--hook NAME` | | 按名称启用 webhook 钩子（定义于 `[[hooks]]` 配置）。可重复。见[守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)。 |
| `--schema PATH` | | JSON Schema **对象**文件路径。约束模型输出与之匹配（结构化输出）。解析出的模型必须支持结构化输出，否则运行会立即失败。见下文说明。 |

**交互性与 `--format`：**`--format` 默认未设置。如果省略它且 stdin 是 TTY，会话以**交互**方式运行。如果给出了 `--format`（`plain` 或 `jsonl`）
**或者** stdin 来自管道，会话则以**非交互**方式运行，从 stdin 读取输入。在内部，未设置的格式按 `plain` 处理。

`run` 没有消息参数：唯一位置参数是 `TAG`。带 `--format` 的非守护模式运行要求通过管道提供非空的 stdin；如果 stdin 是 TTY 则会报错。
恢复会话时如果没有显式指定标签，会还原保存的角色。

**守护模式：**`--daemon` 在回合后保持会话存活。配 `--format jsonl` 得到无界面事件流。连接 TTY 且无 `--format` 时，启动使用空初始输入，终端保持交互。
用 [`octomind send --name <name>`](#octomind-send) 注入后续消息。

**结构化输出（`--schema`）**：传入一个 JSON Schema **对象**文件的路径，即可约束模型的输出。schema 在会话整个生命周期内对每条助手回复生效——跨多回合、恢复和守护模式——
与此同时，底层的工具调用照常进行。如果解析出的模型报告不支持结构化输出，运行在请求提供商之前失败。schema 只是运行时覆盖，不会持久保存，因此恢复会话时需要再次传入。与
`--format jsonl` 搭配最有用。可直接使用的示例见
[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)。

**示例：**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

为远程 AI 会话启动 WebSocket 服务器。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `TAG` | | 角色名或 tap 智能体名 |
| `--host HOST` | | 绑定地址（默认 `127.0.0.1`） |
| `--port PORT` | `-p` | 端口（默认 `8080`） |
| `--sandbox` | | 把文件系统写入限制在工作目录。见[沙箱](#沙箱)。 |
| `--allow-origin ORIGIN` | | 允许某浏览器 `Origin` 头；可重复。未列出的来源会被拒绝；不发送 `Origin` 的原生客户端则无需添加条目。 |

**示例：**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

作为 Agent Client Protocol 智能体经 stdio 运行（用于编辑器集成）。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `TAG` | | 角色名或 tap 智能体名 |
| `--readonly` | | 同 `octomind run --readonly`：只提供并可运行 MCP `readOnlyHint` 注解为 true 的工具，会话不能委派。 |
| `--name NAME` | `-n` | 会话名（客户端创建会话时用） |
| `--resume SESSION` | `-r` | 按名称恢复特定会话 |
| `--resume-recent` | | 恢复最近的会话 |
| `--model MODEL` | `-m` | 覆盖模型（`provider:model` 格式） |
| `--effort LEVEL` | | 覆盖推理强度：`none`、`low`、`medium`、`high`、`xhigh` 或 `max`。不指定时，会话使用角色配置的级别。恢复会话时如果不带此标志，则保持启动时的级别。 |
| `--sandbox` | | 把文件系统写入限制在工作目录。见[沙箱](#沙箱)。 |

**示例：**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

添加或列出注册表 tap（Homebrew 风格的智能体来源）。把下面的 `myorg/my-tap` 和本地路径换成你自己的 tap。
`myorg/my-tap` 解析到仓库 `myorg/octomind-my-tap`。

| 参数 | 说明 |
|----------|-------------|
| `TAP` | tap 标识（`user/repo` 格式）。省略则列出所有 tap。 |
| `PATH` | 可选本地路径。如果提供，则创建指向它的软链接，而不是从 GitHub 克隆。 |

**示例：**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

从默认 tap 的脚手架（[muvon/octomind-tap](https://github.com/muvon/octomind-tap) 中的 `scaffolds/tap/`）创建新 tap 仓库。
渲染模板、校验、运行 `git init` 并把目录注册为本地 tap——起步智能体立即可运行。

| 参数 | 说明 |
|----------|-------------|
| `TAP` | 新 tap 标识（`user/repo` 格式）。 |
| `--agent NAME` | 起步智能体名：小写字母、数字和连字符，不含 `:`。写入 `agents/<name>/default.toml`。默认为仓库名。 |
| `--dir DIR` | 目标目录。默认 `./octomind-<repo>`。 |

**示例：**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

目标必须不存在或为空目录。只要有任何脚手架占位符未被解析，或已安装脚手架声明的校验命令失败，渲染就会失败。

## `octomind untap <TAP>`

移除之前添加的 tap。`TAP` 必填；使用 `octomind tap` 列出的标识。

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

显示所有占位变量及其当前值。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `--preview` | `-p` | 显示每个占位值的简短预览（最多 3 行） |
| `--expand` | `-e` | 显示占位值的完整展开 |

不带标志时 `vars` 以**列表**模式运行（名称加说明）。`--preview` 和 `--expand` 不能同时使用。

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

显示 `octomind vars` 报告的占位集合：`{{DATE}}`、`{{SHELL}}`、`{{OS}}`、`{{BINARIES}}`、`{{CWD}}`、
`{{HOME}}`、`{{SYSTEM}}`（完整系统信息）、`{{CONTEXT}}`（README + git status + git tree）、`{{GIT_STATUS}}`、
`{{GIT_TREE}}` 和 `{{README}}`。（`{{ROLE}}` 在角色提示词中替换，但**不在** `vars` 列出的值中。）

## `octomind send`

向运行中的具名会话注入消息。

该命令适用于任何已启动注入监听器的运行中会话（通常是用 `--daemon` 启动的会话，但不限于此）。消息通过各操作系统对应的传输方式送达会话：

- **Unix**：位于 `<run_dir>/<stem>.sock` 的 Unix 域套接字（长名缩短并附八位 SHA-256 前缀）（运行目录为
  `$XDG_RUNTIME_DIR/octomind/`，该变量未设置时为 `<system tmp>/octomind-<uid>/`）。
- **Windows**：命名管道 `\\.\pipe\octomind-<name>`。

投递成功时会话回复 `ok`；其他回复视为错误并报告。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `--name NAME` | `-n` | 要发送到的运行中会话名（必填） |
| `MESSAGE` | | 消息文本。省略时从 stdin 读。 |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

运行 TOML 文件中定义的多步工作流。

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `NAME|FILE` | | tap 工作流名或本地 TOML 路径。省略则列出可用 tap 工作流。 |
| `--dry-run` | | 校验并打印执行计划，不运行任何步骤 |
| `--format <FORMAT>` | | 仅 `plain` 或 `jsonl`；其他值拒绝。`jsonl` 向 stdout 每步输出一个 `assistant` 事件加最终汇总 `cost` 事件 |

运行工作流时会从 stdin 读取输入，而列出工作流和使用 `--dry-run` 时则不读取。公开 tap 工作流只能引用公开 tap 角色；本地文件无此限制。
每步助手回复、进度、成本和 token 统计写到 **stderr**。在执行某个工作流时，**stdout** 只在 `--dry-run`（执行计划）或 `jsonl` 时有输出。
不指定目标、只列出工作流时，列表同样打印到 stdout。用 `--format jsonl` 时，stdout **随每步完成**输出一行
`{"type":"assistant","content":...,"step":"<name>","session_id":""}`（最终结果就是最后一行），再加一行含汇总 token/成本的
`{"type":"cost",...}`。事件形状与 `octomind run --format jsonl` 相同，多一个标识来源步骤的 `step` 字段（`run` 输出中省略）。
工作流没有单一可恢复会话，所以 `session_id` 为空。见[工作流](../usage/09-workflows.zh-cn.md)。

在工作目录中用这个可运行的单步定义创建 `myflow.toml`：

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

生成 shell 补全脚本。

| 参数 | 说明 |
|----------|-------------|
| `SHELL` | 目标 shell：`bash`、`zsh`、`fish`、`powershell`、`elvish` |

| Shell | 命令 |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

重定向输出前先创建目标目录。对 Zsh：

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

请在 shell 配置中、`compinit` 之前把 `~/.zfunc` 加入 Zsh 的 `fpath`。

**bash**、**zsh**、**fish** 和 **PowerShell** 脚本会为 `octomind run <TAB>` 补全智能体标签和角色名、为 `octomind workflow <TAB>` 补全 tap 工作流、为 `octomind untap <TAB>` 补全已安装的 tap。这些名称来自隐藏的 `complete` 命令。Elvish 脚本不补全这些名称。

## 隐藏的内部命令

常规帮助不列出这些命令，但你仍可以调用。它们由 Octomind 和你的 shell 替你运行。`complete` 读缓存的 tap 数据；未知子命令不打印任何内容。

| 命令 / 参数 | 必填 / 默认 | 含义 |
|---|---|---|
| `complete SUBCOMMAND` | 必填 | `run` 列出智能体标签和已配置角色；`workflow` 列出公开工作流；`untap` 列出已安装的 tap。 |
| `compact --fold PATH --session-file PATH` | 两者都必填 | 一次性 `run` 在退出时启动它，在后台完成尚未做完的压缩。 |
| `engine-tools` | 无参数；仅带 `server` 的构建 | 外部引擎启动它，以使用自己会话的工具。 |
| `acp --copy` | 默认关闭 | 由启动自身副本的会话设置；副本不能再启动副本。 |
| `acp --bound-tap` | 默认关闭；需要 `TAG` 和 `--name` | 由 tap 运行设置，用于加载固定给该次运行的确切清单。 |

```bash
octomind complete run
octomind complete workflow
```

## 沙箱

启用时，沙箱在 Linux 上用 Landlock、macOS 上用 Seatbelt 限制写入，同时保留各后端定义的状态/临时例外。
配置 `sandbox` 设置**或** `--sandbox` 标志任一设置即生效，仅适用于 `run`、`server` 和 `acp`——其他子命令忽略两者。
其他平台记录不支持沙箱。

```bash
octomind run developer --sandbox
```

## 退出码

| 代码 | 含义 |
|------|---------|
| `0` | 成功。 |
| `1` | 命令失败；错误打印到 stderr。提供商调用失败时非守护 `run` 也以 `1` 退出。 |
| `2` | 命令行参数无效（解析器在运行任何东西之前报告）。 |
| `75` | 非交互 `run` 在花费阈值处停止（`max_request_spending_threshold` 或 `max_session_spending_threshold`）。stderr 以 `Stopped: request spending threshold reached` 或 `Stopped: session spending threshold reached` 结尾。会话已保存，可恢复（`EX_TEMPFAIL`）。 |
| `130` | `run` 会话被强制停止：第二次 Ctrl+C，或 Unix 上的 SIGTERM。第一次 Ctrl+C 只取消当前操作。如果第二个停止请求打断了 `server` 的关闭过程，它也以 `130` 退出。 |

交互 TTY 中，会话花费阈值询问 `Do you want to continue? (y/N)`，而不是以 `75` 停止进程。

## 常见问题

- **为什么带 `--format` 时无法启动？** 请通过管道传入非空的提示词；即使在守护模式下，重定向来的空 stdin 也会导致失败。
- **为什么脚本中单独 `--resume` 失败**？请提供会话名称，因为选择器需要交互式 TTY。
- **为什么 `send` 失败**？接收消息的会话必须仍在运行，且注入监听器处于活动状态。只保存在磁盘上、没有运行的会话无法接收消息。
- **为什么钩子失败？**`--hook` 名称必须存在于 `[[hooks]]`；完整钩子配置见
  [守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)。

## 帮助与版本

| 标志 | 简写 | 说明 |
|------|-------|-------------|
| `--help` | `-h` | 根或子命令帮助。 |
| `--version` | `-V` | 根级版本标志；子命令不继承。 |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## 源码地图

CLI 命令注册：[main.rs](../../src/main.rs)。参数结构与行为：[run.rs](../../src/commands/run.rs)、
[config.rs](../../src/commands/config.rs)、[server.rs](../../src/commands/server.rs)、
[acp.rs](../../src/commands/acp.rs)、[tap.rs](../../src/commands/tap.rs)、[untap.rs](../../src/commands/untap.rs)、
[login.rs](../../src/commands/login.rs)、[send.rs](../../src/commands/send.rs)、
[vars.rs](../../src/commands/vars.rs)、
[workflow.rs](../../src/commands/workflow.rs)、[complete.rs](../../src/commands/complete.rs)。工作流文件 schema：[schema.rs](../../src/workflow/schema.rs)。
状态路径：[directories.rs](../../src/directories.rs)。

## 另请参阅

- [会话命令](02-session-commands.zh-cn.md)
- [配置参考](03-config-reference.zh-cn.md)
- [环境变量](04-environment-variables.zh-cn.md)
- [工作流](../usage/09-workflows.zh-cn.md)
