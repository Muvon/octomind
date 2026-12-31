# 配置：用 TOML 配置模型、角色和 MCP

本文介绍如何用 TOML 配置 Octomind 的模型、角色、工具和运行时限制，包括配置文件放在哪里、按什么顺序合并、以及如何覆盖。本指南面向自己维护 TOML 配置的用户。

## 创建和查看配置

当不存在任何 TOML 配置时，Octomind 会自动创建默认配置。你也可以手动创建或查看它：

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

如果配置缺失，那么在第一次以交互方式启动 `octomind` 或 `octomind run` 时，设置向导会先让你选择使用 Octomind hub、使用自己的提供商，或者跳过，然后才写入模板。`octomind configure` 只修改主模型和压缩模型的名称，注释和其他设置都会保留；凭据单独保存在用户级的 `.env` 里。如果你选择了自己的提供商，并且已安装负责检查智能体工作的程序 Besydr，它还会询问是否设置 Besydr 的模型。

默认模板来自 `config-templates/default.toml`，并且嵌入在二进制文件里。旧版本的配置会在加载时自动升级；迁移在替换原文件之前，会先在它旁边写一份带版本号的备份。

## 文件位置

| 平台 | 数据目录 | 主配置文件 |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

数据目录里还存放着已保存的会话、日志、缓存数据和 tap。下面两个环境变量可以改变配置和状态的存放位置：

| 变量 | 作用 |
|----------|--------|
| `OCTOMIND_DATA_DIR` | 替换平台默认的数据目录，配置和其他持久状态都放到这里 |
| `OCTOMIND_CONFIG_PATH` | 指定某个主配置文件；它所在的父目录成为多文件合并目录 |

如果想要一套独立的持久环境，请在启动 Octomind 之前设置好数据目录：

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

要加载另一份已经存在的配置，请使用它的绝对路径。和它放在同一目录下的所有 TOML 文件也会一起加载：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` 并不会改变凭据的位置：用户级的 `.env` 仍然在 `<data-dir>/config/` 下。本机专用的套接字和 PID 文件使用系统的运行时目录或临时目录，而不是 `OCTOMIND_DATA_DIR`。

使用自定义配置路径时，`config --show` 在输出里标注的仍然是标准配置路径，而 `config --upgrade` 作用的也是那个标准路径。不过正常加载时，会自动迁移你选中的那个自定义文件。

## 核心设置

出厂的根级设置以下面这些内容开头。请在任何 TOML 表头之前修改这些已有的键；不要把它们追加到 `[model]` 下面。`version` 留给迁移系统处理，不要手动改。

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

当 `octomind run` 没有收到 tag 时，使用的就是 `default` 的值。`assistant` 是内置 `muvon/tap` 提供的全局助手智能体。如果 `[[roles]]` 里有一个本地角色和某个 tap 智能体同名，本地角色优先。

用下面的命令列出主题并选择一个：

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

所有根级字段和校验规则，请参阅[配置参考](../reference/03-config-reference.zh-cn.md)。

## 模型配置与用途

Octomind 自身调用模型只做两件事：

| 用途 | 配置位置 | 用在哪里 |
|---------|---------------|----------|
| `main` | `[model]` | 当前会话的对话及其缓存保活 |
| `compression` | `[compression.model]` | 对话压缩的判断和摘要 |

`[model]` 设置所有字段，其他配置档都从它出发：

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` 和 `[roles.model]` 接受同样的字段，用作部分覆盖；没有写的值从 `[model]` 继承。出厂模板给压缩单独配了一份完整的配置，模型名为 `octohub:auto`。像 Besydr 这样的插件在它自己的配置里选择模型，而不是在这里。Besydr 的两个模型默认是 `octohub:auto`，需要登录 hub；当你选择自己的提供商时，`octomind configure` 会询问是否设置它们。

模型名称必须写成 `provider:model` 的形式。对交互式命令行来说，模型名的优先级如下：

```text
runtime override > active role profile > tap model mapping > main [model]
```

例如，在配置好提供商凭据之后：

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

这样改变的是会话使用的模型名。压缩仍然保留它自己的模型配置；如果你要从 Octomind hub 迁走，记得把它也一起配置好。参见 [AI 提供商](04-providers.zh-cn.md#自带密钥)。

## 角色与标签

一个名字会优先选中本地的 `[[roles]]` 条目，没有的话则选中同名的 tap 智能体。tap 智能体的标签写成 `<namespace>` 表示某个命名空间的基础智能体（例如 `developer`），写成 `<namespace>:<variant>` 表示私有 tap 里的某个变体（例如 `acme:reviewer`）；`<namespace>:default` 指的就是基础智能体。完整示例、配置继承和工具权限请参阅[角色](06-roles.zh-cn.md)。

## MCP 服务器

默认注册表声明了三个内置 MCP 服务器：

| 服务器 | 工具组 |
|--------|------------|
| `core` | 当启用了压缩注意力或它的治理功能时，提供 `recall` |
| `orchestration` | Tap、定时和监视工具 |
| `runtime` | MCP、技能和能力管理 |

外部服务器使用 `http` 或 `stdio` 方式。对于 stdio，请把 `PROJECT_MCP_COMMAND` 设置为你已安装的 MCP 服务器可执行文件的绝对路径；下面的例子假定它不带任何参数就能在 stdio 上使用 MCP。如果它需要参数，请加到 `args` 里。在将要启动 Octomind 的那个 shell 里导出这个路径（把其中的路径换成你自己的）：

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

把下面的定义保存为配置目录里的 `mcp-project.toml`：

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

然后启动匹配的角色，查看这个服务器：

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` 按角色名精确匹配。对于新加的引用，如果该角色的允许列表不为空，它还会额外加上一条 `project_tools:*` 授权。单单注册并不会启用服务器；需要使用 `auto_bind` 或者角色的 `server_refs`。HTTP 请求头的值支持 `{{ENV:KEY}}`；如果没有显式设置 `Authorization` 请求头，HTTP 客户端可以使用 MCP 授权发现机制。HTTP 方式的设置请参阅 [MCP 工具](07-mcp-tools.zh-cn.md)和[配置参考](../reference/03-config-reference.zh-cn.md#mcp)。

## 多文件配置

Octomind 会合并选定配置目录里的每一个 `*.toml` 文件：

1. 首先加载 `config.toml`。
2. 其他普通 TOML 文件按字母顺序加载。
3. 名为 `mcp-*.toml` 的文件最后加载；`mcp.toml` 算作普通文件。
4. 表会递归合并，后出现的标量值替换先出现的值。
5. 表数组会拼接起来；`name` 相同的条目会去重，只保留最后一个。
6. 其他数组由后出现的值整个替换。

因此，像 `mcp-project.toml` 这样的文件，可以作为对此前声明的同名服务器的显式覆盖。同名数组条目中，最后一个会替换整个条目，所以服务器或角色所需的字段要全部重写一遍。只有文件名恰好是 `config.toml` 的文件才享有最先加载的优先级，即使设置了 `OCTOMIND_CONFIG_PATH` 也是如此。

例如，把下面这段部分覆盖放进 `config.toml` 旁边的 `settings.toml`，然后校验合并结果：

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 重新加载正在运行的进程（Unix）

在发送 SIGHUP 之前，请确认正在运行的进程是 Octomind 0.80.2 或更高版本。更老的版本收到 SIGHUP 可能会直接终止。如果无法确认运行中的版本，就不要发送这个信号。

保存好配置文件之后，向 Octomind 进程发送 SIGHUP：

```bash
kill -HUP <pid>
```

收到 SIGHUP 时，交互式和守护进程方式的 `octomind run`、`octomind acp` 以及 `octomind server` 会按通常的合并顺序重新读取原来的配置目录，并保留最初传入的 `-c` 覆盖项。重新加载不会创建或迁移文件，也不会重读 `.env`。如果进程拒绝某次重新加载，它会在 stderr 或服务日志里说明原因，并继续使用最后一次接受的配置。请改正文件后再发一次信号。发生变化的默认模型和已配置角色模型、新增或修改过的 `[taps]` 模型覆盖项，以及新增或修改过的显式压缩模型（`[compression.model]` 的 `name`），都必须通过和新会话一样的本地凭据检查。删除某个 tap 或显式的压缩模型覆盖项需要重启，因为它回退到的模型可能取决于启动时加载的智能体定义。没有变化的选择在发布时不会再检查，整个过程也不会联系任何提供商。如果配置分成了多个文件，请在全部写完之后再发信号。

原来的进程会继续运行，现有会话和 WebSocket 连接保持打开。新会话，以及下一个请求或收件箱回合，会使用已接受的改动，例如默认模型、请求限制和已配置的命令。正在进行中的回合仍然使用它原来的配置。

现有会话是在应用这次重新加载的时候显示提示，而不是在信号到达的时候。命令行把提示写到 stderr；JSONL 和 WebSocket 发送一个 `status` 帧，ACP 则发送一条智能体思考更新。如果模型变了，提示里会写出新模型；如果会话无法切换，则写出保留的是哪个模型以及原因。在命令行里开启颜色时，这条警告会用黄色高亮显示。

现有的对话记录保留它们最初的系统消息和欢迎消息。明确做过的会话模型选择（包括 `--model` 和 `/model`）以及从磁盘恢复的模型都会保留，WebSocket 的 `/loglevel` 覆盖（包括跨角色切换时）和 WebSocket、ACP 的结构化输出模式也一样。如果新配置无法在现有会话上强制执行它的 JSON schema，或者替换的模型没有通过提供商凭据校验，那么该会话保留原来的模型和请求设置，同时采纳其他可以重新加载的设置。之后一次兼容的重新加载可以再更新模型配置。使用 `commands_v1` 的 WebSocket 客户端在下一次绑定会话时收到更新后的命令菜单，而不是在信号到达时。

下面这些改动需要重启：角色成员关系或默认角色，MCP 服务器条目（包括 URL、命令、工具和超时时间），角色级或全局的工具权限，code mode，能力映射或自动授权，以及会影响工具的注意力和治理开关。沙箱、插件定义、遥测、内置 tap 来源、WebSocket 监听地址、允许的来源和连接令牌都属于启动时设置。修改 `skills.auto_activation`、webhook 定义（`[[hooks]]`）或 `max_session_tokens_threshold` 同样需要重启；一次重新加载只要包含其中任何一项改动，就会整体被拒绝。重新加载不会重启现有的 MCP 连接，也不会重建它们的工具映射。Windows 不支持这个信号。

## Tap 与能力覆盖

`[capabilities]` 用来选择某个 tap 里的提供方文件。当某项能力没有设置覆盖时，它的提供方名称是 `default`：

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` 只修改某个 tap 智能体的模型名；主模型配置的其余部分仍然继承，直到当前角色的配置覆盖它：

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

这些示例要求 tap 里存在选定的能力提供方文件，并且 Ollama 里有选定的模型。把任意一项覆盖应用到现有的表上，然后运行：

```bash
octomind run developer
```

内置 tap 以及它提供的版本由 `[registry] tap` 和 `ref` 设置；参见[配置参考](../reference/03-config-reference.zh-cn.md)。

## 项目指令与模板变量

当工作目录里存在 `AGENTS.md` 时，Octomind 会把它的非空内容作为项目指令加载到新会话里，并展开和角色 `system`、`welcome` 文本相同的那套占位符。

例如，把下面这段文字放进你项目的 `AGENTS.md`：

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| 占位符 | 值 |
|-------------|-------|
| `{{CWD}}` | 当前工作目录 |
| `{{ROLE}}` | 当前角色；展开时没有提供角色则为 `unknown` |
| `{{DATE}}` | 当前日期和时区 |
| `{{SHELL}}` | 当前 shell 信息 |
| `{{OS}}` | 操作系统信息 |
| `{{BINARIES}}` | 检测到的开发工具 |
| `{{GIT_STATUS}}` | Git 状态；不可用时为空字符串 |
| `{{GIT_TREE}}` | 项目文件树；不可用时为空字符串 |
| `{{README}}` | 根目录 README 的内容；不可用时为空字符串 |
| `{{SYSTEM}}` | shell、操作系统、目录和工具信息的组合 |
| `{{CONTEXT}}` | README、Git 状态和文件树上下文的组合 |

用下面的命令查看上下文的值：

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars` 还会额外报告 `{{HOME}}`，但是 `{{HOME}}` 在角色提示词和 `AGENTS.md` 里并不会展开。反过来，角色提示词的展开支持 `{{ROLE}}`，而单独的 `vars` 命令没有当前角色可以列出。

## 故障排查

**为什么我改的配置没有生效**？检查合并目录里排在后面的文件，并确认这个键是否写在正确的表头之下。修改之后请校验一下：

```bash
octomind config --validate
octomind config --show
```

**为什么我导出的凭据被另一个值盖掉了**？加载顺序是 shell 环境变量、用户级的 `<data-dir>/config/.env`，然后是工作目录里的 `.env`；每个后加载的文件都会覆盖先前的值。示例参见 [AI 提供商](04-providers.zh-cn.md#环境文件优先级)。

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)：完整的字段参考
- [环境变量](../reference/04-environment-variables.zh-cn.md)：运行时和凭据变量
- [AI 提供商](04-providers.zh-cn.md)：模型网关和提供商设置
- [压缩](08-compression.zh-cn.md)：压缩的行为与配置
- [Besydr 插件](14-supervisor.zh-cn.md)：`plugins` 列表以及 Besydr 为 octomind 做了什么
- [工作流](09-workflows.zh-cn.md)：外部工作流配置
