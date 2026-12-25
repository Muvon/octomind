# 常见问题与故障排查

当 Octomind 的安装、认证、配置、MCP 工具或会话没有按预期工作时，可以按照本页的步骤进行排查。本指南还涵盖沙箱限制以及 ACP/WebSocket 的启动问题。

## 安装

### 找不到二进制文件

```text
octomind: command not found
```

请确认二进制文件所在目录已加入你的 PATH：

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### 权限不足

如果二进制文件是下载到 `~/.local/bin` 的，请给它加上可执行权限：

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### 架构不对

请下载与你的平台匹配的二进制文件。在 Linux/macOS 上，可以这样查看架构：

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## API 密钥

### 默认的 OctoHub 登录

出厂配置中的主模型和压缩模型配置档默认都是 `octohub:auto`，即 Octomind hub 的模型。登录它：

```bash
octomind login
```

登录成功后，你的 Octomind hub 密钥会以 `OCTOHUB_API_KEY` 的名称保存在 Octomind 的用户级 `.env` 中。
如需替换现有的登录，请使用 `octomind login --force`。在没有浏览器的机器上，可以让命令打印确认 URL：

```bash
octomind login --force --no-browser
```

### 找不到密钥

遇到提供商认证错误时，请检查出厂配置中列出的这些变量：

| 提供商 | 凭据变量 |
|---|---|
| OctoHub | `OCTOHUB_API_KEY`（由 `octomind login` 写入） |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS`（凭据 JSON 路径） |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

例如，把下面的值换成提供商发给你的密钥：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

各提供商的具体配置方法请参阅[环境变量](../reference/04-environment-variables.zh-cn.md)。
加载顺序是进程环境 → `<data-root>/config/.env` → 启动目录下的 `.env`，后加载的值优先。
`OCTOMIND_CONFIG_PATH` 不会改变用户级 `.env` 的位置。如果刚刚登录过却仍然像没有生效，请检查项目的 `.env` 是否覆盖了
`OCTOHUB_API_KEY`。

查看当前配置：

```bash
octomind config --show
```

### 模型格式无效

设置模型时如果不带提供商前缀，会被拒绝，例如出现以下错误：

```text
model must be in provider:model format
```

设置模型时请使用带提供商前缀的完整名称：

```bash
octomind config --model octohub:auto
```

关于当前 TOML 配置档的结构和继承规则，请参阅
[模型配置档与提供商格式](02-migration-guide.zh-cn.md#模型配置档与提供商格式)。

## 配置

### 配置校验失败

```bash
octomind config --validate
```

常见原因是缺少必填字段、TOML 格式无效或取值超出范围。请把你的文件与[默认模板](../../config-templates/default.toml)进行对照。校验项包括：

| 字段 | 可接受的值 |
|---|---|
| 每个解析后模型配置档的 `name` | 提供商工厂接受的名称 |
| `max_session_tokens_threshold` | 最多 `2000000`；`0` 关闭所配置的上限 |
| MCP 服务器 `timeout_seconds` | `1`–`3600` 秒 |
| Webhook `timeout` | `1`–`3600` 秒 |

### 配置未加载

查看已加载的设置：

```bash
octomind config --show
```

在 Linux/macOS 上，默认位置是 `~/.local/share/octomind/config/config.toml`。
Windows 上的位置以及覆盖数据根目录的方法，请参阅[路径与日志](#路径与日志)。
`config --show` 中的路径标题始终显示数据根目录下的默认值，因此无法用它确认自定义的 `OCTOMIND_CONFIG_PATH` 是否生效。
要验证自定义的选择，请按下文所示，在校验时显式设置该路径。

Octomind 会把 `config.toml` 与同一目录下的其他所有 `*.toml` 文件合并：首先是 `config.toml`，然后按字母顺序合并其他文件，
最后按字母顺序应用 `mcp-*.toml` 覆盖文件。因此，一个遗留下来的 `.toml` 备份文件就可能改变实际加载的设置。
角色、服务器等数组中的同名条目会被后面的条目整体替换，而不是逐个字段合并。

你可以覆盖配置文件路径。它必须是某个 `.toml` 文件的完整路径，而不是目录；该文件的父目录随后会用来合并同级的 `*.toml` 文件：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

旧版配置会在启动时、校验之前自动升级。关于备份、手动升级以及加载失败时的恢复方法，请参阅[迁移指南](02-migration-guide.zh-cn.md)。

## MCP 工具

### 找不到工具

静态服务器通过 `server_refs` 或精确的 `auto_bind` 匹配来选择。
交互式 CLI 会话还会额外得到 `schedule` 和 `monitor`，但这项隐式授权不会添加 `tap`。
运行时的 MCP 工具和能力可以在会话过程中添加工具。出厂配置声明了三个内置服务器：`core`、`orchestration` 和 `runtime`。
`filesystem` 是外部的配套服务器，并非内置；只在角色中引用它并不会完成它的配置。可以这样查看解析后实际可用的工具：

```text
/mcp list
/mcp full
```

如果已经安装了 `octocode`，请把下面的服务器和自定义角色添加到配置目录下的同级文件 `reviewer.toml` 中：

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

启动自定义角色：

```bash
octomind run octocode-reviewer
```

另一种做法是在服务器配置块中添加 `auto_bind = ["developer"]`，把它挂接到这个确切的角色名上。当该角色的白名单非空时，自动绑定的服务器会获得整个服务器的通配授权。

`server_refs` 控制角色能看到哪些静态服务器。`allowed_tools` 列表为空表示不做限制；如果列表非空，则还必须授予每一个需要的工具，或者匹配的服务器通配符。

### 服务器无响应

可以用下面的命令检查 MCP 层：

| 命令 | 用途 |
|---|---|
| `/mcp` 或 `/mcp info` | 服务器概览 |
| `/mcp list` | 工具名 |
| `/mcp full` | 工具详情和 schema |
| `/mcp health` | 服务器健康检查 |
| `/mcp dump` | 导出工具定义供查看 |
| `/mcp validate` | 校验工具参数 schema |

```text
/mcp health
/mcp list
/mcp validate
```

遇到启动或握手错误时，请先开启[调试日志](#调试模式)，再重启会话。

对于 stdio 服务器，请确认它的命令在 PATH 中（把示例换成你的服务器的二进制名称）：

```bash
which octocode
```

### 工具权限被拒

请检查角色配置中的 `allowed_tools`：

| 模式 | 含义 |
|---|---|
| `"core:*"` | `core` 的所有可用工具 |
| `"filesystem:view"` | 仅来自已配置 `filesystem` 服务器的 `view` |
| `[]` | 对所选服务器不做白名单过滤 |

要授予 `octocode:*`，可以参照上面的自定义角色示例。要查看哪些 schema 实际进入了会话，请运行：

```text
/mcp full
```

## Tap 与智能体

### 找不到智能体

tap 智能体通过标签来指定：`developer` 是命名空间 `developer` 的基础智能体，`acme:reviewer` 则是命名空间 `acme` 的一个变体。
如果找不到某个标签，请列出当前生效的 tap，并确认对应的智能体文件 `agents/<name>/default.toml`（变体则是
`agents/<namespace>/<variant>.toml`）确实存在。直接放在 `agents/` 下的 `agents/<name>.toml` 不会被识别为智能体，
错误信息会指出它应该位于哪个路径。如果指定的变体不存在，错误信息会列出该命名空间中已有的智能体。

```bash
octomind tap            # list active taps (no URL = list mode)
```

内置的默认 tap（`muvon/tap`）始终作为最后的兜底来源存在，但要解析某个标签，仍然要求它的清单和依赖可用。
如果是你自己拥有的仓库，请换成实际的所有者和 tap 名称：

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### 清单占位符提示

第一次运行某个 tap 智能体时，它的清单可能会提示你输入 `{{INPUT:KEY}}` 的值。你的回答会保存到 `<data-root>/inputs.toml`，以后直接复用。
清单中的 `{{ENV:KEY}}` 从环境变量中读取值；如果变量没有设置，会提示你输入，并把回答保存到启动目录下的 `.env`。
显式设置为空的环境变量值也会被接受。清单中列出的能力从不弹出提示：只要它的配置引用的任何一个密钥没有设置或为空，octomind 就会跳过它，智能体在缺少这些工具的情况下运行；
设置好该密钥并开启新会话后，它就会加载。`{{CWD}}` 代表运行时的工作目录。

如果委派的运行报告缺少输入，请以交互方式运行一次该角色，提供清单所需的值：

```bash
octomind run developer
```

如果错误信息指向的是另一个角色，请使用错误信息中给出的确切标签。

## 会话

### 会话无法恢复

会话保存在 `<data-root>/sessions/` 中。可以在交互式会话中查看：

```text
/list
```

按名称恢复：

```bash
octomind run --resume my-session
```

如果记不清会话名称，可以恢复当前工作目录下最近的一个会话：

```bash
octomind run --resume-recent
```

在终端中单独使用 `--resume` 会打开会话选择器；通过管道运行时则必须指定会话名称。
如果没有显式给出角色标签，恢复会话时会沿用保存下来的角色：

```bash
octomind run --resume
```

### 管道输入失败

`run` 接受的是一个可选的角色或标签，而不是消息参数。请通过管道传入提示词；`--format` 接受 `plain` 或 `jsonl`：

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

如果管道内容为空，命令会以 `No input provided via stdin` 报错退出。当 stdin 是终端时，`--format` 要求通过管道提供输入，除非同时使用了 `--daemon`。

### token 用量过高

可以用下面的命令监控用量：

```text
/info
```

到了任务的分界点，可以用 `/done` 强制压缩。出厂的 `/run reduce` 命令是另一种选择，它会用其 ACP 角色的输出替换会话历史：

```text
/done
```

```text
/run reduce
```

模板中已经启用了自动压缩。要恢复出厂的触发阈值，请在现有的 `[compression]` 表中设置这个键，并把它写在
`[compression.model]` 等嵌套表之前：

```toml
[compression]
threshold = 120000
```

设为 `0` 会关闭自动压缩，但 `/done` 仍然可以绕过阈值和冷却时间的限制进行压缩。自动检查发生在 API 调用和工具结果的边界处；达到触发值并不保证压缩立即运行。
完整的行为说明请参阅[压缩](../usage/08-compression.zh-cn.md)。

### 无法向运行中的会话发送

`send` 需要一个正在运行的会话，只有保存下来的会话文件是不够的。请先在一个终端中启动一个具名的守护进程：

```bash
octomind run --daemon --format jsonl -n my-daemon
```

然后在同一主机的另一个终端中：

```bash
octomind send -n my-daemon "Summarize your current status."
```

当 stdin 是终端时，单独使用 `--daemon` 仍然会保持交互模式。当 stdin 来自管道时，可以省略 `--format`，但初始提示词不能为空：

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

交互式 CLI 会话同样会启动消息监听器。如果套接字不存在或连接失败，请检查会话名称是否正确、进程是否仍在运行，以及两个终端是否使用同一个运行时目录。
在 Unix 上，套接字位于 `$XDG_RUNTIME_DIR/octomind`（当该变量非空时）或 `<system tmp>/octomind-<uid>`。
过长的会话名会被缩短并做哈希处理，以满足套接字路径的长度限制，因此请使用 `send`，不要自己拼接路径。
Windows 上使用 `\\.\pipe\octomind-<name>`。

## 传输方式

### 浏览器 WebSocket 连接返回 403

带有 `Origin` 头的握手请求，其来源必须与某个允许的来源完全一致。不带这个请求头的原生客户端不受此限制。例如，浏览器应用部署在 `http://localhost:3000` 时：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

如需允许其他来源，请重复使用 `--allow-origin`。客户端协议请参阅 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。

### ACP 不显示交互提示符

ACP 通过 stdio 提供一种客户端协议；如果你想要交互式 CLI 会话，请改用 `run`。对于 ACP 客户端，请把它的可执行命令配置为：

```bash
octomind acp
```

如果客户端初始化失败，请在启动它之前开启调试日志，并查看下文列出的 ACP 日志文件。协议消息请参阅 [ACP 协议](../integration/02-acp-protocol.zh-cn.md)。

## 平台与沙箱故障排查

沙箱（`--sandbox` 或根级 `sandbox = true`）适用于 `run`、`server` 和 `acp`：

```bash
octomind run --sandbox
```

请在你打算修改的项目目录中运行它。

| 平台 | 文件系统策略 |
|---|---|
| Linux（Landlock） | 读取不受限；写权限授予 cwd、运行目录（注入套接字、PID 文件），以及（若存在）`~/.local/share`、`<config_dir>/octolib`、`~/.npm`、`/tmp`、`$TMPDIR`、`/dev/null`、`/dev/zero`、`/dev/full`、`/dev/tty` 和 `/dev/pts`。 |
| macOS（Seatbelt） | 可写：cwd、`~/.local/share`、`<config_dir>/octolib`、运行目录、`~/.npm`、`/dev`、`/tmp`、`/private/tmp`、`/private/var/folders`。 |
| Windows | 沙箱请求记录警告后继续运行，不施加操作系统写限制。 |

macOS 还会拒绝读取 `~/.ssh`、`~/.gnupg`、`~/.aws`、`~/.kube`、`~/.config/gcloud`、`~/.azure` 和
`~/.config/op`。在 Linux 上，这些路径只有位于授权目录之外时才受到写保护；如果从主目录启动，整个主目录都会获得写权限。
自定义的 `OCTOMIND_DATA_DIR` 如果位于允许的路径之外，不会自动获得写权限。

### Linux：沙箱不起作用

Landlock 需要内核 5.13+：

```bash
uname -r  # Check kernel version
```

在更旧的内核上，Octomind 不会失败。它以部分限制运行；如果内核不强制执行 Landlock，则完全没有限制。info 日志会说明是哪一种。

### macOS：沙箱权限

Seatbelt 可能会阻止某些操作（包括读取上面列出的凭据目录）。请检查配置中的文件路径，并把需要写入的项目输出移到 cwd 之下。
上面的沙箱调用方式会让 MCP 子进程受到同样的限制。

### Windows：路径问题

默认数据根目录取自 Windows 的 Local AppData，取不到时回退到 `%USERPROFILE%\AppData\Local\octomind`。
请确保 TOML 路径中的反斜杠已经转义，或者使用字面量字符串。例如，在现有的 stdio MCP 服务器配置块中写：

```toml
command = 'C:\Tools\octocode.exe'
```

## 调试模式

开启详细日志：

```text
/loglevel debug
```

如果要诊断启动问题，请在现有配置中设置下面这个根级字段，然后再重启 CLI、ACP 客户端或服务器：

```toml
log_level = "debug"
```

### 路径与日志

`<data-root>` 在 Linux/macOS 上是 `~/.local/share/octomind`，在 Windows 上是 Windows Local AppData 下的
`octomind` 目录。`OCTOMIND_DATA_DIR` 可以覆盖这个根目录。运行时套接字仍然放在本机的运行时目录或临时目录中。

| 状态 | 位置 |
|---|---|
| 配置 | `<data-root>/config/config.toml`；`OCTOMIND_CONFIG_PATH` 选择另一个文件及其同级目录 |
| 共享凭据 | `<data-root>/config/.env` |
| 会话 | `<data-root>/sessions/` |
| 清单输入 | `<data-root>/inputs.toml` |
| CLI 日志 | 终端输出 |
| WebSocket 日志 | `<data-root>/logs/websocket-debug.log` |
| ACP 日志 | `<data-root>/logs/acp-debug.log` |
| ACP 错误 | `<data-root>/logs/acp-errors.jsonl` |

如果要使用单独的数据根目录，请在启动 Octomind 之前设置它：

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

在 Linux/macOS 上可以这样读取 ACP 日志：

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## 另请参阅

- [环境变量](../reference/04-environment-variables.zh-cn.md) — 完整的各提供商 API 密钥清单
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md) — 配置 MCP 服务器和工具
- [本地工具](../usage/17-local-tools.zh-cn.md) — 来自 `.agents/tools/` 的可执行项目工具
- [压缩](../usage/08-compression.zh-cn.md) — 自动上下文压缩如何工作
- [迁移指南](02-migration-guide.zh-cn.md) — 升级、备份和恢复
