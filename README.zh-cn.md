<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind：开源 AI 编程智能体" />
  </a>

  <h3>开源 AI 编程智能体，更省 token。</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [官网](https://octomind.run) · [文档](https://octomind.run/docs/) · [Tap 仓库](https://github.com/muvon/octomind-tap) · [基准测试](#基准测试) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind 在你的终端或 CI 中读取和修改代码，运行命令和测试。在同一个模型 gpt-6.3-astra 上，它每解决一个任务用 1.6M token。Codex CLI 用 2.9M，Pi 用 3.1M，Microsoft 的单工具智能体 [Freehand](https://github.com/microsoft/FreeHand) 用 1.7M。在 65 次单次任务运行中，它们各解决了 53 到 56 次；单次任务运行是指智能体只收到一次请求。Octomind 是我们做的，测试也是我们自己跑的，[每一轮结果都已公开](#同一模型上的-octomind-对比-codex-clifreehand-和-pi)。

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind 与 Codex CLI、Freehand、Pi 在同一模型上的对比，octobench GOLD 测试集，每个客户端 5 轮。gpt-6.1-sol：两者的单次任务运行都解决了 65 次中的 38 次，每解决一项的 token 为 Codex CLI 3.4M、Octomind 2.2M，每解决一项的成本为 $0.59 和 $0.45。gpt-6.2-astra：Codex CLI 解决 65 次中的 56 次，Octomind 53 次，每解决一项的 token 为 3.0M 和 1.5M，每解决一项的成本为 $1.85 和 $1.15。gpt-6.3-astra：Freehand 和 Octomind 都解决了 65 次中的 54 次，每解决一项的 token 为 Freehand 1.7M、Octomind 1.6M，每解决一项的成本为 $1.44 和 $1.36。Pi 解决 65 次中的 56 次，Codex CLI 53 次，每解决一项的 token 为 3.1M 和 2.9M，每解决一项的成本为 $1.88 和 $1.81">
    </picture>
  </a>
</p>

图中是我们测试的全部三个模型。在 gpt-6.1-sol 上，Octomind 每解决一项所用的 token 比 Codex CLI 少约三分之一；在 gpt-6.2-astra 上只有它的一半左右。解决次数的差距太小，分不出胜负。

Octomind 会在三种情况下介入：

- **上下文快满了。** 较早的消息会被摘要替换，智能体可以把原文一字不差地取回。[压缩](doc/usage/08-compression.zh-cn.md)
- **命令违反你的规则。** Octomind 在它执行之前拦下。规则由你写在文件里，你不写就没有任何规则。[护栏](#护栏写在文件里的规则)
- **说“干完了”其实还没干完。** [Besydr](#besydr) 是默认配置自带的插件，它对照你的请求检查工作，有缺漏就让智能体回去继续做。它是闭源的，目前免费。

你可以用 ChatGPT 套餐，用 OpenAI、Anthropic、OpenRouter、DeepSeek 或其他提供商的 API 密钥，或者用你自己机器上的模型。Octomind 本身以 Apache 2.0 开源。

## 快速开始

**1. 安装**（Apple Silicon 上的 macOS、Linux）：

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Windows、Homebrew 及其他方式见[安装](#安装)。

**2. 选择模型来源。** 在终端里启动一次 octomind：

```bash
octomind
```

首次交互运行在写入配置之前，会询问从哪里获取模型：

- **Octomind hub**（推荐）：我们的付费模型服务。在浏览器登录一次，`auto` 为每项工作挑选模型，用你购买的额度付费。
- **你自己的提供商**：OpenRouter、OpenAI、Anthropic、DeepSeek、Ollama Cloud，以及 octomind 支持的所有其他提供商。Octomind 以隐藏输入的方式询问密钥，保存到它自己的 `.env`（只有你能读取），并列出该提供商的模型供你选择。可以用一个模型同时负责主智能体和压缩，也可以分别选择。
- **你的 ChatGPT 套餐**：选择 `chatgpt` 并在浏览器中登录。不需要 API 密钥。
- **在本机上**：你自己运行的任何模型服务器，都选 `local`。它不需要密钥，并列出该服务器上的模型。默认地址是 `localhost:11434`，即 Ollama 使用的地址；其他服务器请设置 `LOCAL_API_URL`。
- **跳过**：保留出厂默认值（`octohub:auto`）。

以后运行 `octomind configure` 即可更改。脚本、管道输入和带 `--format` 的运行永远不会看到这个问题；它们使用默认配置。负责检查智能体工作的程序 [Besydr](#besydr) 使用它自己的两个模型。默认都是 `octohub:auto`，需要登录 hub。如果你选择了自己的提供商，请在第一次会话之后再运行一次 `octomind configure`：那时 Octomind 已经下载了 Besydr，设置向导会询问是否设置它的模型。

**3. 在你的项目中运行智能体**：

```bash
cd ~/your/project
octomind run developer
```

现在你已进入与 `developer` 智能体的会话。输入你想做的事即可。它会读你的代码、运行命令，事先不会询问。首次运行某个智能体时，它可能会安装所需工具并向你索要凭据。界面是普通的命令行提示符，输出带 Markdown 格式，因此在 SSH、`tmux` 和 CI 日志中都能用。

> `developer` 来自默认 tap [`muvon/tap`](https://github.com/muvon/octomind-tap)（一个存放智能体的共享 git 仓库），而不是你的本地配置。不带名称的 `octomind run` 会启动配置中的 `default`，即通用助手 `assistant`。如果你配置中的某个角色与 tap 智能体同名，则该角色优先于 tap 智能体。

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind 修复嵌套范围的 bug，通过全部七个测试，并且没有改动测试文件">
  </a>
</p>

[录制的修 bug 演示](examples/fix-a-bug)：两个失败的测试、智能体的修复，以及一次独立的测试复跑。

## 需要了解的默认行为

- **运行命令前不会询问你。** 在你写下[规则](#护栏写在文件里的规则)之前，智能体可以做它的工具允许的任何事。在 macOS 和 Linux 上，`--sandbox` 阻止向项目之外写入，少数路径除外，例如 `~/.local/share` 和临时文件夹。在 Linux 上需要支持 Landlock 的内核（5.13 或更高版本），否则什么都不会阻止。沙箱不阻止网络访问，也不阻止大多数读取。`--readonly` 启动的智能体只能使用标记为只读的工具。
- **在你设置之前，没有任何花费上限。** `max_request_spending_threshold` 限制单次请求，`max_session_spending_threshold` 限制整个会话，单位都是美元。达到请求上限时，该请求停止。达到会话上限时，终端会话会询问是否继续。非交互运行达到任一上限时，以退出码 75 停止。
- **有一部分是闭源的。** Octomind 在首次使用时下载 [Besydr](#besydr)。在配置里把它那一项设为 `enabled = false`，即可不带它运行。
- **使用情况上报默认开启。** 上报内容绝不包含你的代码或提示词。[发送什么以及如何关闭](#遥测)。

## 工作原理

这张图跟踪一个回合，从你的消息到回答：模型能看到什么、它怎样运行工具、回合什么时候可以结束，以及下一个会话记住什么。左边的 Octomind 运行这个循环。右边的 [Besydr](https://besydr.com) 会在其中五个节点被调用。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="两条泳道。Octomind（开源）运行智能体循环：提示词、组装上下文（AGENTS.md 和技能、压缩）、模型、工具循环（guard、MCP 工具、hook、重复时停止）、回合结束、validator、回复。Besydr（闭源，随 Octomind 免费，besydr.com）响应该循环中的五类事件：每次收到提示词时加入匹配的经验和常设规则；调用工具前可能拒绝某次调用；调用工具后压缩过大的结果并加上循环提示；模型表示完成时运行完成检查；在 /done 或退出时提炼经验，供以后的会话调取">
</picture>

- **模型看到的内容**按每条用户消息组装一次，而不是每轮工具调用都组装：`AGENTS.md`、规则匹配当前提示词的技能（标准 `SKILL.md` 文件夹），以及这些技能需要的工具包（按需启动各自的 MCP 服务器）。Besydr 再加入少量匹配的过往经验和你的常设规则。[技能](doc/usage/15-skills.zh-cn.md) · [学习](doc/usage/13-learning.zh-cn.md)
- **压缩**在对话变长时用摘要替换较早的回合，并保留任务和你最近的几条消息。原始消息保留在会话的归档中，摘要会说明每一部分来自归档里的哪个块。智能体可以用 `recall` 工具把任意一块原样取回。取回的内容就是普通的工具结果，所以之前的消息不变，提示词缓存依然有效。[压缩](doc/usage/08-compression.zh-cn.md)
- **Guard、hook、validator** 是 `.agents/guardrails.toml` 中的规则以及规则调用的脚本。它们是否生效不由任何模型决定，并且在 Besydr 的检查之前运行。[护栏](doc/usage/18-guardrails.zh-cn.md)
- **重复的工具调用轮次**：当完全相同的轮次连续出现 `max_identical_rounds` 次（默认 10）后，回合会结束并给出提示。这是 Octomind 自己做的，有没有 Besydr 都一样。

### Besydr

[Besydr](https://besydr.com) 负责规划工作、检查结果并从中学习。它是一个独立的闭源程序，目前随 Octomind 免费提供。Octomind 本身是开源的（Apache 2.0），运行智能体循环、工具和护栏。

Octomind 以插件方式运行 Besydr。在循环的固定节点上，Octomind 向它发送事件、等待回应并执行：

| 时机 | Besydr 做什么 |
|---|---|
| 每次收到提示词 | 把少量匹配的过往经验和你的常设规则加进模型看到的内容 |
| 调用工具之前 | 检查这一轮调用，只有确认存在冲突时才拒绝某个调用 |
| 调用工具之后 | 把过大的结果裁剪到任务需要的行，并在轮次重复或没有新信息时加上提示 |
| 模型表示已经完成 | 按照根据你的请求生成的清单检查工作；有缺口就让智能体回去继续做 |
| `/done` 或会话结束 | 用你自己的话从会话中提炼经验；以后的会话会调取匹配的条目 |

`/plan` 显示的计划也由 Besydr 创建和推进。新配置会列出 Besydr，Octomind 在首次使用时下载它；之后由一个 Besydr 服务器为你的所有会话服务。它使用自己的两个模型，默认是 `octohub:auto`，需要登录 hub；如果你选择了自己的提供商，`octomind configure` 会询问是否设置它们。在它的配置项上设置 `enabled = false`，即可运行不带它的纯智能体循环。[Octomind 如何运行 Besydr](doc/usage/14-supervisor.zh-cn.md) · [插件协议](doc/integration/05-plugins.zh-cn.md) · [学习](doc/usage/13-learning.zh-cn.md) · [Besydr 文档](https://besydr.com/docs)

## 护栏：写在文件里的规则

在你的仓库里放一个 `.agents/guardrails.toml`，Octomind 就把它的规则应用到你在那里启动的每个会话。无需编译代码，也无需安装插件。不需要任何人点击确认，所以这些规则在 CI、守护进程和定时运行中同样生效。

```toml
# 在一类命令执行之前拦下
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# 在智能体于本会话中运行过 git status 之前，拦下 push
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Run git status and review the changes before pushing."
```

| 层 | 何时运行 | 做什么 |
|---|---|---|
| **Guards** | 工具调用之前 | 按能力（工具的种类，例如 `shell`）、参数（正则）和会话中已经运行过的内容拦截调用。智能体收到你的消息，而不是结果。 |
| **Hooks** | 工具返回结果之后 | 运行你的脚本。如果它以非零状态退出，智能体会把它的 stdout 当作消息收到，并能在同一回合修复 lint 或格式错误。 |
| **Validators** | 回合结束之后 | 在智能体完成时运行你的脚本。如果它以非零状态退出，智能体收到它的 stdout 并开始新的回合，因此不需要有人手动批准改动。 |

如果你熟悉 Claude Code 的 hook：guard 就是用 TOML 写的 `PreToolUse` 拒绝规则，不需要脚本。表中的 hook 对应 `PostToolUse`，validator 对应 `Stop`。

Hook 和 validator 的脚本示例：[护栏指南](doc/usage/18-guardrails.zh-cn.md)。

## 在哪里运行

启动方式有五种。你的角色、工具和护栏在每种方式中表现一致。

| 接入方式 | 用途 | 文档 |
|---|---|---|
| 交互式 CLI | 日常工作，任何领域 | [会话](doc/usage/05-sessions.zh-cn.md) |
| 非交互（`--format plain` / `jsonl`） | CI、脚本、定时任务 | [CLI 参考](doc/reference/01-cli-reference.zh-cn.md) |
| 守护进程 + `send` | 后台智能体、持续监控 | [守护进程与 hook](doc/integration/03-daemon-and-hooks.zh-cn.md) |
| WebSocket（`octomind server`） | IDE 插件、仪表盘、集成 | [WebSocket 服务器](doc/integration/01-websocket-server.zh-cn.md) |
| ACP（`octomind acp`） | 在 Zed、JetBrains、VS Code、Neovim 或任何 ACP 编辑器中使用智能体 | [ACP 协议](doc/integration/02-acp-protocol.zh-cn.md) |

```bash
# 交互模式
octomind run developer

# 非交互模式：CI、脚本、自动化
echo "Explain the auth module" | octomind run developer --format plain

# 守护进程：让它常驻，从另一个终端与它对话
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

需要机器可读的结果？传入 `--schema schema.json`，把最终回复约束为符合某个 JSON Schema（需要模型支持结构化输出）。参见[结构化输出](doc/usage/11-structured-output.zh-cn.md)。

## 功能

| 功能 | 你能得到什么 | 了解更多 |
|---|---|---|
| **智能体与 tap** | 打包好的智能体，带模型、提示词、MCP 服务器和权限；首次使用时安装其工具依赖 | [Tap 系统](doc/integration/04-tap-system.zh-cn.md) |
| **模型** | Octomind hub、你的 ChatGPT 套餐、你自己的 API 密钥或本地模型；每个角色可以用不同的模型 | [提供商与模型](doc/usage/04-providers.zh-cn.md) |
| **角色** | 按角色设置模型、系统提示词和工具 | [角色](doc/usage/06-roles.zh-cn.md) |
| **工作流** | 多步骤流水线，每一步有自己的模型和工具集 | [工作流](doc/usage/09-workflows.zh-cn.md) |
| **MCP 客户端** | 支持 OAuth 的 stdio 和 Streamable HTTP 服务器；会话中途可启用或停用 | [MCP 工具](doc/usage/07-mcp-tools.zh-cn.md) |
| **Agent Skills** | 标准 `SKILL.md` 技能，依次来自会话的 tap 命名空间、项目的 `.agents/skills/` 和 `~/.agents/skills/`。按需激活，因此上下文保持精简 | [技能](doc/usage/15-skills.zh-cn.md) |
| **项目本地工具** | `.agents/tools/` 中的可执行脚本自动注册为工具 | [本地工具](doc/usage/17-local-tools.zh-cn.md) |
| **插件与 `AGENTS.md`** | 来自 tap、`.agents/plugins/` 或 `~/.config/agents/plugins/` 的 Agent Plugins（`plugin.json` + 技能 + `mcp.json`）；项目的 `AGENTS.md` 在会话开始时加载 | [配置](doc/usage/03-configuration.zh-cn.md) |
| **Besydr** | 规划工作、检查是否完成、缩短过长的工具输出，并按项目和角色保存经验 | [Besydr](#besydr) |
| **沙箱** | `--sandbox` 阻止向工作目录之外写入，少数路径除外，例如 `~/.local/share` 和临时文件夹。它使用 Landlock（Linux）或 Seatbelt（macOS），所有 shell、MCP 服务器和子智能体都继承它 | [配置参考](doc/reference/03-config-reference.zh-cn.md) |
| **Token 效率** | 按提示词缓存价格核算成本，并且只在预计省下的多于花掉的时候运行压缩 | [Token 效率](doc/usage/16-token-efficiency.zh-cn.md) |

### 智能体

一个智能体就是一个文件：`agents/<name>/default.toml`。里面是提示词、模型、MCP 服务器和工具权限，你不用写代码。专业知识来自技能，当你的请求匹配时技能就会加载。智能体通过 [tap](doc/integration/04-tap-system.zh-cn.md) 分享，tap 是一个其他人可以添加的 git 仓库。私有 tap 可以添加你自己的智能体变体，例如 `acme:reviewer`。

```bash
octomind run developer            # 工程工作
octomind run doctor               # 健康问题
octomind run lawyer               # 法律问题；各司法辖区的流程是技能
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # 预加载一个专长技能
octomind run developer --readonly # 只有标记为只读的工具可以运行
```

运行一个智能体时，会从 tap 下载它的文件、安装它需要的程序、收集它的凭据、启动相应的 MCP 服务器，然后打开会话。

构建并注册你自己的：

```bash
octomind tap init yourteam/my-tap   # 生成脚手架、校验、git 初始化并在本地注册
octomind tap yourteam/my-tap        # 发布到 GitHub 后，在另一台机器上执行
```

`octomind-` 前缀会自动添加：`yourteam/my-tap` 对应仓库
`yourteam/octomind-my-tap`。

## 基准测试

测量使用 [octobench](https://github.com/Muvon/octobench)，一个基于开源项目已合并 pull request 构建的基准测试。每个智能体在修复前的仓库中工作；由合并的修复中预留的测试判定通过与否。这些是已公布的结果，并非对当前这份代码检出的测量。

### 同一模型上的 Octomind 对比 Codex CLI、Freehand 和 Pi

octobench 的 GOLD 测试集包含 13 个单次任务和两段 15 轮、超出模型上下文窗口的序列。对每个模型，Octomind 和另一个客户端在 2026 年 11 月 8 日至 12 月 27 日之间，以相同的推理强度和上下文窗口把整套测试各跑五次。Pi 和 Codex CLI 也在 gpt-6.3-astra 上各跑五次，时间为 12 月 23 日至 27 日。一次“解决”指通过一个单次任务或通过一个序列轮次。

| 模型 | 客户端 | 解决的单次任务运行 | 通过的序列轮次 | 每解决一项的 token | 每解决一项的成本 |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |
| | Freehand | 54/65 | 140/140 | 1.7M | $1.44 |
| | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Octomind | 54/65 | 140/140 | 1.6M | $1.36 |

- **解决数相同，token 比 Codex CLI 少。** 在 gpt-6.1-sol 上，两个客户端都解决了 65 次单次任务运行中的 38 次，并通过了全部 140 个计分序列轮次。一轮中 Octomind 用了 76.6M token，Codex CLI 用了 122.4M。
- **gpt-6.2-astra 上的解决数差距并非明显差异。** Codex CLI 解决了 56 次单次任务运行，Octomind 53 次；octobench 的配对检验给出 p=0.45。一轮中 Octomind 用了 54.5M token，Codex CLI 用了 114.8M。
- **在 gpt-6.3-astra 上与 Freehand 接近。** 两者都解决了 65 次单次任务运行中的 54 次，并通过了全部 140 个计分序列轮次。一轮的成本 Octomind 为 $52.78，Freehand 为 $55.94：token 总量接近，但 Freehand 有更多 token 按输入全价计费，输出也更多（[成本为何不同](https://octomind.run/blog/octomind-vs-freehand)）。
- **最长的序列上 Octomind 用的 token 更少，其他多数条目上 Freehand 更少。** DuckDB 序列的 token 中位数 Octomind 为 16.3M，Freehand 为 29.9M。在 ESLint 序列（2.2M 对 6.4M）和 13 个单次任务中的 12 个上，Freehand 用的 token 更少。在两者都解决的工作上逐项比较，Freehand 也更便宜（相对成本指数 0.80 对 1.11），它的各轮所用智能体时间也更短（2.8 小时对 3.6 小时）。
- **在 gpt-6.3-astra 上，Pi 和 Codex CLI 用的 token 更多。** 65 次单次任务运行中，[Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) 解决了 56 次，Codex CLI 53 次，并非明显差异；两者都通过了全部 140 个计分序列轮次。一轮中 Pi 用了 120.9M token，Codex CLI 用了 110.8M，几乎全是缓存读取；智能体时间分别为 4.3 小时和 3.1 小时。一轮中 Octomind 用了 63.9M token，Freehand 用了 64.6M。
- **每一轮都公开。** 记分卡：[gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra)。每轮记录：Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md)，Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md)，Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md)，Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md)。测试集如何挑选：[GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md)。

### 四个智能体跑 25 个任务

2026 年 7 月 30 日的运行：**从已合并的 pull request 中采集的 25 个任务**，涵盖 Python、PHP、Rust、C++ 和 JavaScript，四个智能体。Claude Code、Codex 和 opencode 运行时未做调优。Octomind 使用了针对 glm-5.2 调整过的设置，所用版本还多了一项检查：智能体过早停下时，会让它回去继续做。

| | 解决数 | 评审总分 / 2500 | 成本 | 实际耗时 |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **框架很重要。** opencode 使用了相同的模型和端点；octomind 解决 24 个对 19 个，成本约为一半。这里比较的是整个框架（包括 octomind 调整过的设置），而不是单个功能。
- **glm-5.2 没有提示词缓存。** 它按全额输入价格付费，而 Opus 约 97% 的上下文重读按缓存价计费。octomind 在解决数、成本和实际耗时上仍然胜过 claude code。codex 更便宜也更快，但解决的任务更少。
- **可复现。** 逐用例表格、产物和复现指南：[BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md)。背景：[博客文章](https://octomind.run/blog/coding-agent-benchmark-real-prs)。

## 安装

| 方式 | 命令 |
|---|---|
| **安装脚本**（推荐） | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **安装脚本**（Windows PowerShell） | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew**（macOS） | `brew install muvon/tap/octomind` |
| **Scoop**（Windows） | 先 `scoop bucket add muvon https://github.com/Muvon/scoop-bucket`，再 `scoop install muvon/octomind` |
| **Cargo**（Rust 1.95+） | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **从源码构建** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

安装脚本会检测你的操作系统和架构（x86_64/aarch64 上的 Linux、Apple Silicon 上的 macOS），并安装到 `~/.local/bin/`。传入 `--install-dir <DIR>` 或设置 `OCTOMIND_INSTALL_DIR` 可覆盖该位置。在 Windows（x86_64/aarch64）上，`install.ps1` 安装到 `%LOCALAPPDATA%\octomind\bin` 并把它加入你的用户 `PATH`；它同样遵循 `OCTOMIND_INSTALL_DIR` 和 `OCTOMIND_VERSION`。`install.sh` 在 Git Bash 或 MSYS2 中仍然可用。

**找不到命令？** 把安装目录加入你的 `PATH`：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

从源码构建需要 `protoc`；各操作系统的前置条件见[从源码构建](doc/dev/01-building-from-source.zh-cn.md)。

验证：

```bash
octomind --version
octomind config      # 生成默认配置
octomind run         # 开始第一个会话
```

Shell 补全：`octomind completion <bash|zsh|fish|elvish|powershell>`。

### 模型接入

随时运行 `octomind configure` 可在 hub 和你自己的提供商之间切换。它只改两个模型名称（主模型、压缩模型），保留配置的其余部分和注释。如果你选择了自己的提供商且已安装 Besydr，它还会询问是否设置 Besydr 的两个模型。

**Octomind hub**：在 `octomind configure` 中选择 hub，或运行 `octomind login`（你在浏览器中确认一个验证码，类似 `gh auth login`）。两种方式都会把 hub 密钥保存在你的机器上。默认配置已经使用 `octohub:auto`。[了解更多](https://octomind.run/hub)。

**ChatGPT 套餐** — 在 `octomind configure` 中选择 `chatgpt`，并在浏览器中登录。之后 Octomind 使用你的套餐，而不是 API 密钥。

**使用自己的密钥** — 在 `octomind configure` 中选择你的提供商。如果想手动设置，请设置该提供商的环境变量（`OPENROUTER_API_KEY`、`OPENAI_API_KEY`、`ANTHROPIC_API_KEY`、`DEEPSEEK_API_KEY` 等），并把该提供商的模型写进配置。压缩模型默认也是 `octohub:auto`，所以两个都要改：

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

提供商详情和按角色覆盖：[提供商与模型](doc/usage/04-providers.zh-cn.md)。

## 配置

配置文件在 macOS 和 Linux 上位于 `~/.local/share/octomind/config/config.toml`，在 Windows 上位于 `%LOCALAPPDATA%/octomind/config/` 下。设置 `OCTOMIND_DATA_DIR` 可覆盖数据根目录。

```bash
octomind config --show       # 查看当前配置
octomind config --validate   # 校验配置
```

用 `-c` 为单次运行覆盖任意值：

```bash
octomind run -c max_identical_rounds=0
```

在 Unix 上，请先确认正在运行的进程是 Octomind 0.80.2 或更高版本；旧版本收到 SIGHUP 时可能会直接终止。
然后向正在运行的 `octomind run`、`octomind acp` 或 `octomind server` 发送 `kill -HUP <pid>`，即可
[不重启而重新加载配置](doc/usage/03-configuration.zh-cn.md#重新加载正在运行的进程unix)。

完整参考：[配置参考](doc/reference/03-config-reference.zh-cn.md) · [环境变量](doc/reference/04-environment-variables.zh-cn.md)。

### 会话命令

| 命令 | 说明 |
|---|---|
| `/help` | 显示所有命令 |
| `/info` | token 用量和成本 |
| `/model anthropic:claude-sonnet-5-5` | 会话中途切换模型 |
| `/role developer` | 切换到已配置的角色或 tap 智能体 |
| `/new Review auth` | 开始一个新会话（标题可选） |
| `/done` | 强制压缩上下文（装有 Besydr 插件时，同时开始提炼经验） |
| `/exit` | 退出会话 |

完整列表：[会话命令](doc/reference/02-session-commands.zh-cn.md)。

### 遥测

Octomind 会上报使用情况：用了哪些命令、工具和模型，以及耗时、token 数、错误类型，还有 panic 发生在 Octomind 的哪个源文件、哪一行。除非你登录了 Octomind hub，否则上报是匿名的；登录后，上报会关联到你的账户。上报内容绝不包含你的代码、提示词、文件路径、工具参数或环境变量的值。首次在终端运行时会提示一次遥测已开启，`OCTOMIND_TELEMETRY=log` 会打印上报内容而不发送。关闭方式有三种，任选其一：

```bash
export DO_NOT_TRACK=1          # 跨工具通用标准，优先生效
export OCTOMIND_TELEMETRY=0    # 对此 shell 中后续的命令生效
# 或在 config.toml 中设置 `telemetry = false`
```

确切的字段列表：[遥测](doc/reference/04-environment-variables.zh-cn.md#遥测)。

## 文档

| 从这里开始 | 深入了解 | 集成 | 参考 |
|---|---|---|---|
| [安装](doc/usage/01-installation.zh-cn.md) | [角色](doc/usage/06-roles.zh-cn.md) | [WebSocket 服务器](doc/integration/01-websocket-server.zh-cn.md) | [CLI](doc/reference/01-cli-reference.zh-cn.md) |
| [快速开始](doc/usage/02-quickstart.zh-cn.md) | [工作流](doc/usage/09-workflows.zh-cn.md) | [ACP 协议](doc/integration/02-acp-protocol.zh-cn.md) | [配置](doc/reference/03-config-reference.zh-cn.md) |
| [配置](doc/usage/03-configuration.zh-cn.md) | [压缩](doc/usage/08-compression.zh-cn.md) | [守护进程与 hook](doc/integration/03-daemon-and-hooks.zh-cn.md) | [会话命令](doc/reference/02-session-commands.zh-cn.md) |
| [提供商与模型](doc/usage/04-providers.zh-cn.md) | [护栏](doc/usage/18-guardrails.zh-cn.md) | [编辑器集成](doc/usage/12-editor-integration.zh-cn.md) | [环境变量](doc/reference/04-environment-variables.zh-cn.md) |

完整索引：[doc/README.md](doc/README.zh-cn.md) · 在线版：[octomind.run/docs](https://octomind.run/docs/)。

## 参与贡献

最有帮助的是**智能体和技能**。一位心脏科医生可以发布 `doctor-medication-info` 技能，一位税务律师可以发布 `lawyer-us-law`，一位安全研究员可以发布 `security-code-review`。只需一个 `SKILL.md` 文件，所有遇到同类问题的人就能得到一个懂这个领域的智能体。

- [如何编写 tap 智能体](https://github.com/muvon/octomind-tap)
- [待解决的 issue](https://github.com/Muvon/octomind/issues/171)

也欢迎代码贡献。推送之前请设置好 hook 并跑一遍检查：

```bash
pip install pre-commit && pre-commit install
make dev    # 格式检查、check、在 4 组 feature 上运行 Clippy、调试版测试
```

提交信息遵循 [Conventional Commits](https://www.conventionalcommits.org)。完整指南、架构概览和代码约定：[CONTRIBUTING.md](CONTRIBUTING.md) · 内部实现：[架构](doc/dev/02-architecture.zh-cn.md)。

社区参与遵循我们的[行为准则](CODE_OF_CONDUCT.md)。请按照[安全政策](SECURITY.md)私下报告漏洞。

## 许可证

Apache License 2.0，见 [LICENSE](LICENSE)。

---

<div align="center">
  <strong>Octomind</strong> 由 <a href="https://muvon.io">Muvon</a> 出品 · <a href="https://octomind.run">官网</a> · <a href="https://octomind.run/docs/">文档</a>
</div>
