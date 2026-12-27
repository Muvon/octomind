<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind：开源编程智能体框架" />
  </a>

  <h3>终端里的开源编程智能体，模型由你选择。</h3>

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

Octomind 能读取和修改你的代码、运行命令、搜索你的仓库。它支持 OpenAI、Anthropic、OpenRouter、DeepSeek、Ollama 等提供商。它不会要求你逐个批准工具调用：你把它不许做的事写成文件里的[规则](#护栏策略即代码)，这样同一个智能体就能在无人看管的 CI 中运行。默认情况下没有这个文件，它可以使用角色允许的所有工具。

在 macOS（Apple Silicon）或 Linux 上安装，然后在你的项目里启动。首次运行时它会询问使用哪个模型提供商。[Windows、Homebrew 及其他方式](#安装)。

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

与 Codex CLI 使用同一模型时，Octomind 在 gpt-6.1-sol 上每解决一项任务少用约三分之一的 token，在 gpt-6.2-astra 上少用一半。与微软的单工具智能体 [Freehand](https://github.com/microsoft/FreeHand) 在 gpt-6.3-astra 上对比，它解决的单次任务一样多，每解决一项所用的 token 也大致相同：

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind 与 Codex CLI、Freehand、Pi 在同一模型上的对比，octobench GOLD 测试集，每个客户端 5 轮。gpt-6.1-sol：两者的单次任务运行都解决了 65 次中的 38 次，每解决一项的 token 为 Codex CLI 3.4M、Octomind 2.2M，每解决一项的成本为 $0.59 和 $0.45。gpt-6.2-astra：Codex CLI 解决 65 次中的 56 次，Octomind 53 次，每解决一项的 token 为 3.0M 和 1.5M，每解决一项的成本为 $1.85 和 $1.15。gpt-6.3-astra：Freehand 和 Octomind 都解决了 65 次中的 54 次，两者每解决一项的 token 都是 1.7M，每解决一项的成本为 Freehand $1.45、Octomind $1.37。gpt-6.3-astra 上另一组：Pi 解决 65 次中的 56 次，Codex CLI 53 次，每解决一项的 token 为 3.1M 和 2.9M，每解决一项的成本为 $1.88 和 $1.81">
    </picture>
  </a>
</p>

单次任务的解决率在 gpt-6.1-sol 上相同，在 gpt-6.3-astra 上与 Freehand 相同，在 gpt-6.2-astra 上没有明显差异（65 次中 Codex CLI 56 次，Octomind 53 次）。Pi 和 Codex CLI 作为单独一组运行 gpt-6.3-astra，在 65 次中分别解决 56 次和 53 次。[具体数字和每轮记录](#同一模型上的-octomind-对比-codex-clifreehand-和-pi)。

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind 修复嵌套范围的 bug，通过全部七个测试，并且没有改动测试文件">
  </a>
</p>

[录制的修 bug 演示](examples/fix-a-bug)：两个失败的测试、智能体的修复，以及一次独立的测试复跑。

Octomind 以 Apache 2.0 许可证开源。默认安装还会下载 [Besydr](#besydr)，一个免费、闭源的插件，负责规划工作、检查结果并从中学习。改一行配置即可关闭。

## 工作原理

这张图跟踪一个回合，从你的消息到回答：模型能看到什么、它怎样运行工具、回合什么时候可以结束，以及下一个会话记住什么。左边的 Octomind 运行这个循环。右边的 [Besydr](https://besydr.com) 会在其中五个节点被调用。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="两条泳道。Octomind（开源）运行智能体循环：提示词、组装上下文（AGENTS.md 和技能、压缩）、模型、工具循环（guard、MCP 工具、hook、重复时停止）、回合结束、validator、回复。Besydr（闭源，随 Octomind 免费，besydr.com）响应该循环中的五类事件：每次收到提示词时加入匹配的经验和常设规则；调用工具前可能拒绝某次调用；调用工具后压缩过大的结果并加上循环提示；模型表示完成时运行完成检查；在 /done 或退出时提炼经验，供以后的会话调取">
</picture>

- **模型看到的内容**按每条用户消息组装一次，而不是每轮工具调用都组装：`AGENTS.md`、规则匹配当前提示词的技能（标准 `SKILL.md` 文件夹），以及这些技能需要的工具包（按需启动各自的 MCP 服务器）。Besydr 再加入少量匹配的过往经验和你的常设规则。[技能](doc/usage/15-skills.zh-cn.md) · [学习](doc/usage/13-learning.zh-cn.md)
- **压缩**在对话变长时用摘要替换较早的回合。原始消息保留在会话的归档中，摘要会说明每一部分来自归档里的哪个块。智能体可以用 `recall` 工具把任意一块原样取回。它作为普通的工具结果到达，所以它之前的消息不变，提示词缓存依然有效。[压缩](doc/usage/08-compression.zh-cn.md)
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

`/plan` 显示的计划也由 Besydr 创建和推进。新配置会列出 Besydr，Octomind 在首次使用时下载它；之后由一个 Besydr 服务器为你的所有会话服务。在它的配置项上设置 `enabled = false`，即可运行不带它的纯智能体循环。[Octomind 如何运行 Besydr](doc/usage/14-supervisor.zh-cn.md) · [插件协议](doc/integration/05-plugins.zh-cn.md) · [学习](doc/usage/13-learning.zh-cn.md) · [Besydr 文档](https://besydr.com/docs)

## 为什么选择 Octomind？

Octomind 是为长任务和无人盯着的运行打造的：

- **用文件里的规则代替批准提示。** [护栏](doc/usage/18-guardrails.zh-cn.md)是 TOML 规则和脚本：guard 在工具调用前运行，hook 在拿到结果后运行，validator 在回合结束后运行。不需要任何人点击，因此在 CI、守护进程和定时任务中同样生效。
- **公开的基准测试。** 任务、每轮记录和复现指南都可以从[基准测试](#基准测试)一节找到。
- **现成的智能体。** `octomind run developer` 从 [tap](doc/integration/04-tap-system.zh-cn.md) 拉取打包好的智能体（提示词、模型、MCP 服务器、工具权限）。一个智能体就是一个文件 `agents/<name>/default.toml`，它的专长是技能，在你的请求匹配时加载；私有 tap 可以添加 `acme:reviewer` 这样的变体。用一个仓库就能发布你自己的。
- **长会话。** [压缩](doc/usage/08-compression.zh-cn.md)缩短长对话中较早的部分，保留任务本身和你最近的几条消息。
- **边工作边了解项目。** 通过 [Besydr](https://besydr.com)，你提出的纠正和规则会变成经验，引用你的原话，限定在对应的项目和角色内，并在以后的会话中再次出现。[学习](doc/usage/13-learning.zh-cn.md)
- **任意模型，任意预算。** 使用 Octomind hub 或你自己的密钥（OpenRouter、Anthropic、OpenAI、DeepSeek、Ollama 等），按角色选择模型，并限制每个请求和每个会话的花费。达到会话上限时，终端会话会询问 y/N；达到请求上限时，它停止该请求。非交互运行在任一上限处都以退出码 75 停止。
- **纯 TOML 配置。** 模型、工具、角色、护栏和预算都在 TOML 文件中设置，不需要写代码。

```bash
# 交互模式
octomind run developer

# 非交互模式：CI、脚本、自动化
echo "Explain the auth module" | octomind run developer --format plain

# 守护进程：让它常驻，从另一个终端与它对话
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## 快速开始

**1. 安装**（macOS、Linux）：

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Windows 上，在 PowerShell 中：

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

macOS 上也可以用 Homebrew 安装：

```bash
brew install muvon/tap/octomind
```

**2. 选择模型来源。** 在终端里启动一次 octomind：

```bash
octomind
```

首次交互运行在写入配置之前，会询问从哪里获取模型：

- **Octomind hub**（推荐）：在浏览器登录一次，`auto` 为每项工作挑选模型，用你购买的额度付费。
- **你自己的提供商**：OpenRouter、OpenAI、Anthropic、DeepSeek、Ollama Cloud，以及 octomind 支持的所有其他提供商。Octomind 以隐藏输入的方式询问密钥，保存到它自己的 `.env`（只有你能读取），并列出该提供商的模型供你选择。可以用一个模型同时负责主智能体和压缩，也可以分别选择。
- **在本机上**：对你运行的任何模型服务器选择 `local`。它不需要密钥，并列出该服务器上的模型。默认地址是 `localhost:11434`，即 Ollama 使用的地址；其他服务器请设置 `LOCAL_API_URL`。Besydr 有自己的模型设置。
- **跳过**：保留出厂默认值（`octohub:auto`）。

以后运行 `octomind configure` 即可更改。脚本、管道输入和带 `--format` 的运行永远不会看到这个界面；它们使用默认配置。

**3. 在你的项目中运行智能体**：

```bash
cd ~/your/project
octomind run developer
```

现在你已进入与 `developer` 智能体的会话。它会自己读代码、运行命令。界面是带 Markdown 渲染的普通命令行提示符：没有需要学习的 TUI，因此在 SSH、`tmux` 和 CI 日志中都能用。首次运行某个智能体时，它可能会安装所需工具并向你索要凭据。

> `developer` 来自默认 tap [`muvon/tap`](https://github.com/muvon/octomind-tap)，而不是你的本地配置。直接运行 `octomind run` 会启动配置中的 `default`，即全局助手 `assistant`。如果你配置中的某个角色与 tap 智能体同名，则该角色优先于 tap 智能体。

## 基准测试

测量使用 [octobench](https://github.com/Muvon/octobench)，一个基于开源项目已合并 pull request 构建的基准测试。每个智能体在修复前的仓库中工作；由合并的修复中预留的测试判定通过与否。这些是已公布的结果，并非对当前这份代码检出的测量。

### 同一模型上的 Octomind 对比 Codex CLI、Freehand 和 Pi

octobench 的 GOLD 测试集包含 13 个单次任务和两段 15 轮、超出模型上下文窗口的序列。对每个模型，Octomind 和另一个客户端在 2026 年 11 月 8 日至 12 月 23 日之间，以相同的推理强度和上下文窗口把整套测试各跑五次。随后，Pi 和 Codex CLI 作为第二组，于 12 月 23 日至 27 日在 gpt-6.3-astra 上同样各跑五次。一次“解决”指通过一个单次任务或通过一个序列轮次。

| 模型 | 客户端 | 解决的单次任务运行 | 通过的序列轮次 | 每解决一项的 token | 每解决一项的成本 |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1.7M | $1.45 |
| | Octomind | 54/65 | 137/140 | 1.7M | $1.37 |
| gpt-6.3-astra，第二组 | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |

- **解决数相同，token 比 Codex CLI 少。** 在 gpt-6.1-sol 上，两个客户端都解决了 65 次单次任务运行中的 38 次，并通过了全部 140 个计分序列轮次。一轮中 Octomind 用了 76.6M token，Codex CLI 用了 122.4M。
- **gpt-6.2-astra 上的解决数差距并非明显差异。** Codex CLI 解决了 56 次单次任务运行，Octomind 53 次；octobench 的配对检验给出 p=0.45。一轮中 Octomind 用了 54.5M token，Codex CLI 用了 114.8M。
- **在 gpt-6.3-astra 上与 Freehand 接近。** 两者都解决了 65 次单次任务运行中的 54 次。一轮的成本 Octomind 为 $52.47，Freehand 为 $56.05：token 总量接近，但 Freehand 有更多 token 按输入全价计费，输出也更多（[成本为何不同](https://octomind.run/blog/octomind-vs-freehand)）。Octomind 漏掉了三个序列轮次，Freehand 一个也没漏；这三次失手都出在原始提示词没有提到的检查上（[协议修订](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)）。
- **最长的序列上 Octomind 用的 token 更少，其他多数条目上 Freehand 更少。** DuckDB 序列的 token 中位数 Octomind 为 16.3M，Freehand 为 29.9M。在 ESLint 序列（2.4M 对 5.6M）和 13 个单次任务中的 12 个上，Freehand 用的 token 更少。在两者都解决的工作上逐项比较，Freehand 也更便宜（相对成本指数 0.82 对 1.09），它的各轮所用智能体时间也更短（2.8 小时对 3.6 小时）。
- **Pi 和 Codex CLI 作为单独一组运行 gpt-6.3-astra。** 65 次单次任务运行中，[Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) 解决了 56 次，Codex CLI 53 次，并非明显差异；两者都通过了全部 140 个计分序列轮次。一轮中 Pi 用了 120.9M token，Codex CLI 用了 110.8M，几乎全是缓存读取；智能体时间分别为 4.3 小时和 3.1 小时。第一组的一轮中，Octomind 用了 63.2M token，Freehand 用了 64.8M。两组的运行日期不同，其中一条 ESLint 提示词的措辞也不同（[协议修订](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)），因此跨组的数字只反映量级，不是受控对比。
- **每一轮都公开。** 记分卡：[gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra)。每轮记录：Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md)，Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md)，Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md)，Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md)。测试集如何挑选：[GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md)。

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

## 护栏：策略即代码

在你的仓库里放一个 `.agents/guardrails.toml`，Octomind 就把它的规则应用到你在那里启动的每个会话。没有代码需要编译，也没有插件需要安装。

```toml
# 调用前拒绝：在一类调用执行之前拦下
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# 条件规则：只有当智能体在本会话中运行过 git status 之后才触发
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| 层 | 何时运行 | 做什么 |
|---|---|---|
| **Guards** | 工具调用之前 | 按能力（工具的种类，例如 `shell`）、参数（正则）和会话中已经运行过的内容拦截调用。智能体收到你的消息，而不是结果。 |
| **Hooks** | 工具返回结果之后 | 运行你的脚本。如果它以非零状态退出，智能体会把它的 stdout 当作消息收到，并能在同一回合修复 lint 或格式错误。 |
| **Validators** | 回合结束之后 | 在智能体完成时运行你的脚本。如果它以非零状态退出，智能体收到它的 stdout 并开始新的回合，因此不需要有人手动批准改动。 |

如果你熟悉 Claude Code 的 hook：guard 是用 TOML 声明的 `PreToolUse` 拒绝，hook 是 `PostToolUse`，validator 是 `Stop`。常见情况不需要写脚本。

Hook 和 validator 的脚本示例：[护栏指南](doc/usage/18-guardrails.zh-cn.md)。

## 一个框架，五种接入方式

你的角色、工具和护栏在这五种方式中表现一致。

| 接入方式 | 用途 | 文档 |
|---|---|---|
| 交互式 CLI | 日常工作，任何领域 | [会话](doc/usage/05-sessions.zh-cn.md) |
| 非交互（`--format plain` / `jsonl`） | CI、脚本、定时任务 | [CLI 参考](doc/reference/01-cli-reference.zh-cn.md) |
| 守护进程 + `send` | 后台智能体、持续监控 | [守护进程与 hook](doc/integration/03-daemon-and-hooks.zh-cn.md) |
| WebSocket（`octomind server`） | IDE 插件、仪表盘、集成 | [WebSocket 服务器](doc/integration/01-websocket-server.zh-cn.md) |
| ACP（`octomind acp`） | 在 Zed、JetBrains、VS Code、Neovim 或任何 ACP 编辑器中使用智能体 | [ACP 协议](doc/integration/02-acp-protocol.zh-cn.md) |

需要机器可读的结果？传入 `--schema schema.json`，把最终回复约束为符合某个 JSON Schema（需要模型支持结构化输出）。参见[结构化输出](doc/usage/11-structured-output.zh-cn.md)。

## 功能

| 功能 | 你能得到什么 | 了解更多 |
|---|---|---|
| **智能体与 tap** | 打包好的智能体，带模型、提示词、MCP 服务器和权限；首次使用时安装其工具依赖 | [Tap 系统](doc/integration/04-tap-system.zh-cn.md) |
| **角色** | 按角色设置模型、系统提示词和工具 | [角色](doc/usage/06-roles.zh-cn.md) |
| **工作流** | 多步骤流水线，每一步有自己的模型和工具集 | [工作流](doc/usage/09-workflows.zh-cn.md) |
| **MCP 客户端** | 支持 OAuth 的 stdio 和 Streamable HTTP 服务器；会话中途可启用或停用 | [MCP 工具](doc/usage/07-mcp-tools.zh-cn.md) |
| **Agent Skills** | 标准 `SKILL.md` 技能，依次来自会话的 tap 命名空间、项目的 `.agents/skills/` 和 `~/.agents/skills/`。按需激活，因此上下文保持精简 | [技能](doc/usage/15-skills.zh-cn.md) |
| **项目本地工具** | `.agents/tools/` 中的可执行脚本自动注册为工具 | [本地工具](doc/usage/17-local-tools.zh-cn.md) |
| **插件与 `AGENTS.md`** | 来自 tap、`.agents/plugins/` 或 `~/.config/agents/plugins/` 的 Agent Plugins（`plugin.json` + 技能 + `mcp.json`）；项目的 `AGENTS.md` 在会话开始时加载 | [配置](doc/usage/03-configuration.zh-cn.md) |
| **Besydr** | 规划工作、检查是否完成、缩短过长的工具输出，并按项目和角色保存经验。它是一个独立的闭源程序，目前随 Octomind 免费，Octomind 以插件方式运行它；`enabled = false` 可将其关闭 | [besydr.com](https://besydr.com)、[Octomind 如何运行它](doc/usage/14-supervisor.zh-cn.md)、[学习](doc/usage/13-learning.zh-cn.md) |
| **沙箱** | `--sandbox` 阻止向工作目录之外写入，少数路径除外，例如 `~/.local/share` 和临时文件夹。它使用 Landlock（Linux）或 Seatbelt（macOS），所有 shell、MCP 服务器和子智能体都继承它 | [配置参考](doc/reference/03-config-reference.zh-cn.md) |
| **Token 效率** | 按提示词缓存价格核算成本，并且只在预计省下的多于花掉的时候运行压缩 | [Token 效率](doc/usage/16-token-efficiency.zh-cn.md) |

### 智能体

```bash
octomind run developer            # 工程工作
octomind run doctor               # 健康问题
octomind run lawyer               # 法律问题；各司法辖区的流程是技能
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # 预加载一个专长技能
octomind run developer --readonly # 只有标记为只读的工具可以运行
```

运行一个智能体时，会从 tap 仓库获取它的清单、安装所需的二进制文件、解析凭据、启动相应的 MCP 服务器，然后打开会话。

构建并注册你自己的：

```bash
octomind tap init yourteam/my-tap   # 生成脚手架、校验、git 初始化并在本地注册
octomind tap yourteam/my-tap        # 发布到 GitHub 后，在另一台机器上执行
```

`octomind-` 前缀会自动添加：`yourteam/my-tap` 对应仓库
`yourteam/octomind-my-tap`。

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

随时运行 `octomind configure` 可在 hub 和你自己的提供商之间切换。它只改两个模型名称（主模型、压缩模型），保留配置的其余部分和注释。

**Octomind hub**：在 `octomind configure` 中选择 hub，或运行 `octomind login`（你在浏览器中确认一个验证码，类似 `gh auth login`）。两种方式都会把 hub 密钥保存在你的机器上。默认配置已经使用 `octohub:auto`。[了解更多](https://octomind.run/hub)。

**自带密钥**：在 `octomind configure` 中选择你的提供商。若要手动设置，请设置该提供商的环境变量（`OPENROUTER_API_KEY`、`OPENAI_API_KEY`、`ANTHROPIC_API_KEY`、`DEEPSEEK_API_KEY` 等），并让模型配置表指向它。压缩配置默认也是 `octohub:auto`，所以两处都要改：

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

Octomind 会上报匿名使用数据：使用了哪些命令、工具和模型，以及耗时、token 数、错误类型，还有触发 panic 时 Octomind 中的源文件和行号。它从不发送你的代码、提示词、文件路径、工具参数或环境变量值。首次在终端运行时会提示一次遥测已开启，`OCTOMIND_TELEMETRY=log` 则打印要发送的内容而不实际发送。以下三种方式任选其一即可关闭：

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
- [待解决的 issue](https://github.com/muvon/octomind/issues)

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
