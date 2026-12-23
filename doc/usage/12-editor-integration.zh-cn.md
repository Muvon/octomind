# 编辑器集成：经 ACP 的 Neovim、Zed 和 JetBrains

当你要把支持 ACP 的编辑器或客户端（如 Neovim、Zed 或 JetBrains）接入 Octomind、让它充当编程智能体时，请使用本指南。内容涵盖启动命令、会话设置、MCP 注入、支持的提示词内容和故障排查。

## 开始使用

| 编辑器 | 如何启动 ACP 智能体 | 章节 |
|--------|----------------------------|---------|
| Neovim | 插件配置的子进程 | [Neovim](#neovim) |
| Zed | 原生外部 ACP 智能体 | [Zed](#zed) |
| JetBrains IDE | AI Assistant 外部 ACP 智能体 | [JetBrains IDEs](#jetbrains-ides) |

Octomind 可以作为 ACP 智能体运行，通过 stdio 使用 JSON-RPC 通信：

```bash
octomind acp assistant
```

在客户端中把可执行文件设为 `octomind`，参数设为 `acp`、`assistant`。编辑器会把它作为子进程启动，并通过 stdio 上的 JSON-RPC 与它通信。常规的 ACP 追踪日志写入数据目录下 `logs/` 子目录中的文件。stdout 只留给 JSON-RPC 使用；如果故障发生在 ACP 日志初始化之前，请检查进程的退出状态和 stderr。

作为位置参数的角色名或标签是可选的。省略时，智能体使用你配置中的默认角色（出厂默认为 `assistant`）。`TAG` 可以是：

- 配置中的**本地角色名**，或者
- 用标签指定的 **tap 智能体**：`<namespace>` 表示某个命名空间的基础智能体（如 `developer`），`<namespace>:<variant>` 表示私有 tap 中的变体（如 `acme:reviewer`）。

与 tap 智能体同名的本地角色优先。`<namespace>:default` 是基础智能体 `<namespace>`。

要启动某个 tap 角色，请运行：

```bash
octomind acp developer
```

省略标签时使用配置中的 `default`，即 `assistant`。tap 智能体的名称必须能从已安装或已拉取的清单中解析出来。内置的默认 tap 是 `muvon/tap`。

每个 ACP 会话还会启动一个后台收件箱监视器。它无需等待用户输入提示词，就会处理内部排队的定时任务、监视器、tap 运行、分离任务、技能、护栏反馈和后台智能体结果；这些内容以用户侧消息块的形式出现在编辑器中。由 `octomind run` 负责的 `octomind send` 监听器和 webhook 监听器，ACP 不会启动。

## 配置启动命令

| 参数 | 说明 |
|------|-------------|
| `TAG` | 智能体名称（如 `developer`）或本地角色名。省略时使用配置中的默认值。 |
| `--readonly` | 只提供并运行 MCP `readOnlyHint` 注解为 true 的工具。没有该注解的工具视为会修改数据，因此会话没有 shell，也不能委派任务。该模式在整个会话内固定不变，恢复会话时一并还原。它限制的是模型可以调用的工具；你自己配置的脚本（技能的 `validate` 脚本、护栏脚本、钩子）仍会运行。 |
| `--name`、`-n` | 下一个 `new_session` 请求优先使用的会话名 |
| `--resume`、`-r` | 在下一个 `new_session` 请求中按名称恢复指定会话 |
| `--resume-recent` | 恢复当前工作目录中最近的会话 |
| `--model`、`-m` | 覆盖由该智能体启动的会话所用的模型名（优先级：运行时 > 角色 > tap > 主 `[model]`） |
| `--sandbox` | 以启动时的工作目录为基准应用平台沙箱；见配置参考 |

如果要给会话命名或指定要恢复的会话，请在编辑器的参数列表中加上相应参数：

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

要覆盖模型或启用沙箱，请运行：

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`、`--resume` 和 `--resume-recent` 只作用于第一个 `session/new` 请求。模型选项对 ACP 进程整个生命周期内创建或加载的所有会话都有效。请在项目目录中启动进程；`session/new` 也会提供会话的工作目录。

本仓库没有实现各编辑器插件的配置格式。请在客户端的外部智能体设置中填写上面的可执行文件和参数列表；下面的协议示例说明连接中 Octomind 这一端的行为。

## Neovim

> 下面的编辑器端代码片段仅作示例。插件的配置结构会随时间变化，请对照各插件的最新文档确认。

### CodeCompanion.nvim

CodeCompanion 没有内置 `octomind` 适配器，因此需要把 Octomind 配置为自定义 ACP 适配器。请根据你安装的 CodeCompanion 版本进行调整。

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

要选用其他 tap 智能体，把 `assistant` 换成它的名称，如 `developer`；`{ "acp" }` 使用配置中的默认值 `assistant`。

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed 原生支持 ACP，外部 ACP 智能体配置在 `agent_servers` 下；自定义智能体条目需要 `"type": "custom"`，以及 `command`、`args` 和 `env`。把下面内容添加到 Zed 的 `settings.json`：

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

可以把 `assistant` 换成 `developer` 等其他智能体名称，或者去掉第二个参数以使用配置中的默认值。权威的 schema 请查阅 Zed 的外部智能体配置文档。

## JetBrains IDEs

JetBrains IDE 通过 AI Assistant 插件提供支持。请配置一个外部 ACP 智能体：

1. 打开 **Settings > Tools > AI Assistant**
2. 添加外部智能体
3. 把命令设为 `octomind acp assistant`（可以把 `assistant` 换成 `developer` 等其他智能体名称，或省略它以使用配置中的默认值）

权威的 schema 请查阅 JetBrains AI Assistant 的外部智能体文档。

## 创建和恢复会话

ACP 客户端先初始化连接，再创建会话。下面的 JSON-RPC 请求要逐行发送；每发送一个请求，都要等到响应后再发下一个。请把 `/absolute/project` 换成你的实际项目路径：

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

后续请求要使用返回的 `sessionId`；下面的 `session-id-from-new` 代表这个返回值：

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

智能体声明支持 `loadSession`。客户端可以直接按已保存的 ID 恢复会话：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## MCP 服务器注入

编辑器可以通过 ACP 的 `session/new` 和 `session/load` 请求，向 Octomind 会话注入额外的 MCP 服务器。具体行为如下：

- **只作用于单个会话**：注入的服务器会合并到该会话专用的配置快照中，并只为该会话添加到角色的 `server_refs`。你的基础配置永远不会被修改。
- **支持的传输方式**：仅 `stdio` 和 `HTTP`。智能体在初始化时声明支持 HTTP MCP（`mcp_capabilities.http = true`），因此客户端会提供 HTTP 服务器。
- **不支持的传输方式**：`SSE` 和任何未知的传输方式都会被跳过（记录日志，但不连接）。
- **超时**：注入的服务器每次操作超时为 30 秒；工具进度会重置空闲截止时间，绝对上限为该值的 20 倍。
- **凭据**：当前的转换器会复制 stdio 的命令和参数以及 HTTP 的名称和 URL，但会忽略 ACP stdio 的 `env` 条目和 HTTP 的 `headers`。请在 Octomind 配置或父进程环境中配置凭据。
- **重名**：配置中已有的服务器优先；注入不会替换同名服务器。角色的工具过滤器仍然生效，因此只添加服务器引用并不保证它的工具可见。

假设本地 HTTP 服务器已在 3000 端口监听：

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

用 `/mcp full` 查看最终可用的工具。带认证的 TOML 服务器配置示例见 [MCP 工具](07-mcp-tools.zh-cn.md)。

## 附加文件、图片和视频

ACP 接受文本块、嵌入文本资源（@ 提及的文件）、本地文件链接、内联 base64 图片，以及 MIME 类型以 `video/` 开头的嵌入 blob 资源。提示词中的所有图片和视频都会附加。音频和其他 blob 资源仍不支持。

嵌入的文本会放进标有其 URI 的代码块中，并保持它在提示词文本中的原有顺序：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

只有当资源链接解析出的路径位于会话工作目录内时，它才会按 UTF-8 文本读取：

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

指向该目录之外的链接（包括通过符号链接逃逸的情况）、远程链接、不存在的文件、目录和无效的 UTF-8，都只会在提示词中留下一条简短说明。Octomind 不会抓取远程资源链接。嵌入文本和链接文本共享与工具结果相同的单条提示词 token 上限 `mcp_response_tokens_threshold`（默认 `20000`）。超出上限的部分会被截断，并附上提示。

下面是一个具体的图片示例，这条 JSON-RPC 提示词附加了一张单像素 PNG：

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

对于视频，请用文件的 base64 字节构造资源块：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

把 `BASE64_VIDEO_BYTES` 换成编码后的视频数据，并把该块与文本一起放进 `session/prompt.params.prompt`。URI 只用来标识资源，处理程序实际读取的是 `blob`。所选模型必须支持你发送的媒体类型。

## 可用斜杠命令

ACP 智能体目前在会话中声明 **26 个命令名**。发送时名称**不带开头的 `/`**，由客户端在显示时补上：

`help`、`role`、`model`、`done`、`info`、`clear`、`copy`、`context`、`list`、`session`、`run`、`workflow`、`mcp`、`plan`、`prompt`、`image`、`video`、`loglevel`、`report`、`skill`、`effort`、`schedule`、`agents`、`usage`、`login`、`exit`

说明：

- 菜单里缺少一些已注册的命令，同时包含两个不受支持的名称。`/share`、`/analyze`、`/rename`、`/reply` 和 `/status` 等命令没有通过 ACP 声明。手动输入 `/reply` 仍会运行，但它以 JSON 文本返回引用内容，而不是填入编辑器的输入框。
- `/done` 在 ACP 中有专门处理：它压缩对话并报告结果。如果后面带有指令（`/done <instructions>`），智能体会先压缩、发送压缩状态，再把这些指令当作普通提示词处理。
- 有两个已声明的名称没有接入共享的斜杠命令分发器：`session` 和 `agents`。调用它们时，ACP 会报告不支持。客户端的会话管理请用 ACP 的 `session/new`/`session/load`，查看活动请用 `/status agents`。
- `/workflow` 按名称运行 tap 工作流：单独输入 `/workflow` 会列出工作流，`/workflow <name>` 显示定义但不运行，`/workflow <name> <input>` 运行工作流，并在结束时返回输出和费用。磁盘上的工作流文件仍然通过 `octomind workflow` CLI 运行。
- `/effort` 接受 `low`、`medium`、`high`、`xhigh` 或 `max`（声明的输入提示只显示前三个）。
- 支持任意斜杠输入的编辑器可能会发送菜单里没有的其他已注册命令；未知的斜杠命令会收到“不支持”的响应，而不会传给模型。

如果客户端接受任意斜杠输入，可以这样使用：

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

声明的 `/done` 描述中提到了自动提交，但它的处理程序实际做的是压缩对话（装有从会话中学习的插件时，还会启动经验提取），并不提交任何改动。带后续指令的 `/done` 只在提示词路径中有这种特殊行为。

### 编程式命令执行

除了斜杠命令菜单，客户端还可以通过 ACP 扩展协议方法 `_octomind/command` 以编程方式调用命令。请求携带 `{ session_id, command, args }`，响应返回 `{ success, output, error }`，其中 `output` 是结构化 JSON。`command` 的值必须包含开头的斜杠：

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

除了检查外层的 `success`，还要检查 `output.command_type` 及该命令特有的数据：命令即使已被处理，也可能在结构化输出中返回错误。这个扩展方法不会执行提示词路径中 `/done <instructions>` 的后续处理。

## 费用和用量上报

会话运行期间，智能体会在会话通知中发出 `SessionInfoUpdate`，其 `_meta["octomind.usage"]` 载荷包含 `session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens` 和 `reasoning_tokens`。能透传 `_meta` 的客户端可以实时显示费用和 token 用量。用量块的结构如下（数值仅为示例）：

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## 角色工具选择

所选角色决定请求哪些 MCP 服务器以及如何过滤工具；这只是配置，并不是独立的安全边界。用 `[[roles]]` 和确切的 `name` 值定义本地角色。配置方法见 [角色](06-roles.zh-cn.md)，进程层面的限制见 [配置参考](../reference/03-config-reference.zh-cn.md#root-level-settings)。

## 故障排查

**找不到智能体：** 请确认编辑器能找到可执行文件，并且请求的角色能够解析。检查 CLI 是否可用：

```bash
command -v octomind
octomind acp --help
```

**无响应/卡住：**

- 使用出厂的 `octohub:auto` 配置档时，先运行 `octomind login`；直接使用某个提供商的模型时，要确保它的凭据变量能传到编辑器进程
- 编辑器可能需要继承 shell 的环境变量
- 运行时错误请查看 `~/.local/share/octomind/logs/acp-debug.log`

**工具不可用：**

- 确认该角色的 `server_refs` 和 `allowed_tools` 配置正确
- 在 `~/.local/share/octomind/logs/acp-errors.jsonl` 中查看结构化的错误详情

**智能体完全无法启动：**

- ACP 追踪或错误收集器初始化失败时，错误写入 `acp-init-errors.log`。更早阶段的配置或角色错误仍可能输出到 stderr，因此请在客户端中捕获子进程的退出状态和 stderr。

以上是 macOS/Linux 上的默认路径。Windows 使用 `%LOCALAPPDATA%/octomind/logs/`；`OCTOMIND_DATA_DIR` 会迁移整个数据目录树。使用默认位置时，可以在 shell 中运行：

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**为什么处理后台结果时，请求要排队等待？** 提示词、扩展命令和收件箱任务共用按会话划分的互斥锁，因此同一会话内它们串行执行。

## 源码参考

- [启动参数](../../src/commands/acp.rs)
- [会话、提示词内容、菜单和 MCP 注入](../../src/acp/agent.rs)
- [命令扩展](../../src/acp/commands.rs)
- [日志初始化](../../src/acp/mod.rs)
- [数据路径](../../src/directories.rs)

## 另请参阅

- [ACP 协议](../integration/02-acp-protocol.zh-cn.md) — 完整握手、能力和会话生命周期
- [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md) — 另一种集成传输
- [CLI 参考](../reference/01-cli-reference.zh-cn.md) — 完整 `octomind` 命令和参数参考
- [会话命令](../reference/02-session-commands.zh-cn.md) — 全部交互会话命令
