# Octomind 文档：开源 AI 编程智能体 CLI

Octomind 是面向终端的开源 AI 编程智能体和智能体运行时。它是一个 Rust 二进制文件，使用你选择的模型，并从 MCP 服务器获取工具。这些指南介绍如何安装、配置和运行它，以及如何参与它的 Rust 代码开发。建议先从一个终端会话开始，再去了解自动化、集成和开发。

## 从这里开始

安装二进制文件并登录你的 Octomind 账户。默认配置使用 Octomind hub 的模型：

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` 会让你在浏览器和 CLI 中确认验证码，然后把 hub 密钥保存到 Octomind 自己的 `config/.env`，把账户凭据保存到 `config/auth.json`。它不会改变你的模型选择。新配置使用 `assistant` 作为默认智能体，使用 `octohub:auto` 作为模型名。完整的设置步骤请参阅[安装](usage/01-installation.zh-cn.md)和[快速上手](usage/02-quickstart.zh-cn.md)。

## 配置

在添加角色或工具之前，先查看你的配置并检查有没有错误：

```bash
octomind config --show
octomind config --validate
```

默认配置在 Linux/macOS 上位于 `~/.local/share/octomind/config/`，在 Windows 上位于 `%LOCALAPPDATA%/octomind/config/`。设置 `OCTOMIND_DATA_DIR` 可以把 Octomind 的所有数据放到另一个文件夹：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

关于配置文件的合并和覆盖，请参阅[配置](usage/03-configuration.zh-cn.md)；如果要自己提供提供商凭据，请参阅 [AI 提供商](usage/04-providers.zh-cn.md#自带密钥)。

## 运行

创建或恢复一个命名的交互会话：

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

在会话中列出命令，查看哪些工具已启用：

```text
/help
/mcp
/exit
```

用于自动化时，通过 stdin 管道传入提示词，并选择 `plain` 或 `jsonl` 输出：

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`octomind run` 的参数是要启动的智能体，所以消息要通过 stdin 传入。常驻的工作进程请参阅[守护进程与钩子](integration/03-daemon-and-hooks.zh-cn.md)，多步骤运行请参阅[工作流](usage/09-workflows.zh-cn.md)。

## 使用指南

| 文档 | 说明 |
|----------|-------------|
| [安装](usage/01-installation.zh-cn.md) | 推荐设置、其他安装方式和 shell 补全 |
| [快速上手](usage/02-quickstart.zh-cn.md) | 首个会话、常用命令和非交互使用 |
| [配置](usage/03-configuration.zh-cn.md) | 配置位置、合并、模型、角色和 MCP 服务器 |
| [提供商](usage/04-providers.zh-cn.md) | Octomind hub、提供商凭据、模型选择和本地 CLI 后端 |
| [会话](usage/05-sessions.zh-cn.md) | 交互会话、持久化和多模态输入 |
| [角色](usage/06-roles.zh-cn.md) | 角色、提示词、权限和工具访问 |
| [MCP 工具](usage/07-mcp-tools.zh-cn.md) | 内置工具和运行时工具管理 |
| [压缩](usage/08-compression.zh-cn.md) | 自动上下文压缩 |
| [工作流](usage/09-workflows.zh-cn.md) | 多步 AI 处理工作流 |
| [命令与智能体](usage/10-commands-and-layers.zh-cn.md) | 自定义命令、智能体和提示词 |
| [结构化输出](usage/11-structured-output.zh-cn.md) | 面向自动化的 JSON Schema 输出 |
| [编辑器集成](usage/12-editor-integration.zh-cn.md) | Neovim、Zed 和 JetBrains 设置 |
| [学习](usage/13-learning.zh-cn.md) | 来自过往会话的经验，由 Besydr 插件提供 |
| [Besydr 插件](usage/14-supervisor.zh-cn.md) | 完成检查、计划和缩短工具结果，由 Besydr 插件提供 |
| [技能](usage/15-skills.zh-cn.md) | 自动激活的技能和校验器 |
| [token 效率](usage/16-token-efficiency.zh-cn.md) | Octomind 如何让上下文保持小巧，以及你可以调整什么 |
| [本地工具](usage/17-local-tools.zh-cn.md) | 作为 MCP 工具暴露的项目本地脚本 |
| [护栏](usage/18-guardrails.zh-cn.md) | 阻止工具调用的项目规则，以及检查结果的脚本 |

## 集成指南

| 文档 | 说明 |
|----------|-------------|
| [WebSocket 服务器](integration/01-websocket-server.zh-cn.md) | 经 WebSocket 的远程会话 |
| [ACP 协议](integration/02-acp-protocol.zh-cn.md) | Agent Client Protocol 集成 |
| [守护进程与钩子](integration/03-daemon-and-hooks.zh-cn.md) | 长时间会话和 webhook 监听器 |
| [Tap 系统](integration/04-tap-system.zh-cn.md) | 智能体、技能、能力和工作流注册表 |
| [插件](integration/05-plugins.zh-cn.md) | 编写插件参考：事件、效果和配置 |
| [外部引擎](integration/06-outside-engines.zh-cn.md) | 一个客户端同时支持 Claude Code、Codex、Antigravity、OpenCode 和 Pi |
| [使用 Octomind 登录](integration/07-login-with-octomind.zh-cn.md) | 让用户用 Octomind 账户登录你的网站 |

## 使用场景

| 文档 | 说明 |
|----------|-------------|
| [CI/CD 代码审查](use-cases/01-ci-cd-code-review.zh-cn.md) | 结构化输出的自动审查 |
| [事件驱动智能体](use-cases/02-event-driven-agent.zh-cn.md) | 由 webhook 驱动的守护会话 |
| [自定义工作流](use-cases/03-custom-development-workflow.zh-cn.md) | 多阶段开发工作流 |
| [Web 仪表盘](use-cases/04-web-dashboard-integration.zh-cn.md) | 经 WebSocket 嵌入会话 |
| [多智能体委派](use-cases/05-multi-agent-delegation.zh-cn.md) | 把工作委派给专门智能体 |
| [动态 MCP 服务器](use-cases/06-dynamic-mcp-servers.zh-cn.md) | 运行时工具服务器配置 |
| [定时任务](use-cases/07-scheduled-tasks.zh-cn.md) | 定时消息和周期工作 |
| [长时间开发](use-cases/08-long-running-development.zh-cn.md) | 命名会话和恢复流程 |
| [自定义钩子](use-cases/09-custom-hooks.zh-cn.md) | 脚本支撑的 webhook 集成 |
| [安全智能体：沙箱与护栏](use-cases/10-safe-agent-sandbox-and-guardrails.zh-cn.md) | 阻止破坏性命令并验证智能体工作 |
| [可预期的 AI 花费](use-cases/11-keep-ai-spend-predictable.zh-cn.md) | 花费检查点、按角色模型和用量报告 |
| [让“完成”真的完成](use-cases/12-make-done-mean-done.zh-cn.md) | 完成检查、计划检查和测试校验器 |
| [用技能固化项目规范](use-cases/13-teach-project-conventions-with-skills.zh-cn.md) | 自动激活技能和规范校验器 |
| [从过往会话学习](use-cases/14-learn-from-past-sessions.zh-cn.md) | 把纠正带到下一个会话 |
| [项目脚本即工具](use-cases/15-expose-project-scripts-as-tools.zh-cn.md) | 让智能体经本地工具运行你的检查 |
| [构建并分享智能体](use-cases/16-build-and-share-an-agent.zh-cn.md) | 创建、发布并安装 tap 智能体 |
| [读懂代码库](use-cases/17-understand-an-unfamiliar-codebase.zh-cn.md) | 以源码为依据熟悉陌生仓库 |
| [私有代码、本地模型](use-cases/18-private-code-with-local-models.zh-cn.md) | 私有角色走 Ollama，其他走云端 |
| [并行扇出求第二意见](use-cases/19-compare-models-with-parallel-fanout.zh-cn.md) | 并行分支和评判步骤 |
| [动态扇出研究](use-cases/20-research-a-topic-with-dynamic-fanout.zh-cn.md) | 规划器驱动的并行调查 |
| [实现–审查–修复循环](use-cases/21-implement-review-fix-loop.zh-cn.md) | 有界图工作流直到审查通过 |
| [从 Git 历史生成发布说明](use-cases/22-release-notes-from-git-history.zh-cn.md) | 纯文本草稿和经 schema 校验的发布数据 |

## 开发指南

| 文档 | 说明 |
|----------|-------------|
| [从源码构建](dev/01-building-from-source.zh-cn.md) | Rust 设置和开发构建 |
| [架构](dev/02-architecture.zh-cn.md) | 源码模块和内部流程 |
| [MCP 服务器开发](dev/03-mcp-server-development.zh-cn.md) | 为 Octomind 构建 MCP 服务器 |
| [学习基准测试](dev/05-learning-benchmark.zh-cn.md) | 学习功能交给 Besydr 之后，学习基准测试的去向 |
| [添加引擎](dev/06-adding-an-engine.zh-cn.md) | 接入另一个可以运行会话的编程程序 |

## 常见问题

如果按默认方式安装后 shell 找不到二进制文件，请把安装目录加入当前 shell 的路径：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

登录无法打开本地浏览器时，改为打印 URL：

```bash
octomind login --no-browser
```

如果使用管道的命令卡住不动，请确认管道上游的程序会关闭 stdin，因为 Octomind 要读完整个提示词才开始处理。遇到配置和凭据错误时，请先运行上文的 `octomind config --validate`，再查阅下面的指南。

## 故障排查和参考

| 文档 | 说明 |
|----------|-------------|
| [常见问题](troubleshooting/01-common-issues.zh-cn.md) | 安装、配置、提供商和会话问题 |
| [迁移指南](troubleshooting/02-migration-guide.zh-cn.md) | 升级旧版配置 |
| [CLI 参考](reference/01-cli-reference.zh-cn.md) | CLI 子命令和参数 |
| [会话命令](reference/02-session-commands.zh-cn.md) | 交互式斜杠命令 |
| [配置参考](reference/03-config-reference.zh-cn.md) | 配置字段和默认值 |
| [环境变量](reference/04-environment-variables.zh-cn.md) | 凭据、覆盖和运行时变量 |

## 另请参阅

- [架构](dev/02-architecture.zh-cn.md)
- [CLI 参考](reference/01-cli-reference.zh-cn.md)
- [常见问题](troubleshooting/01-common-issues.zh-cn.md)
- [GitHub 仓库](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [提供商库](https://github.com/muvon/octolib)
- [OctoHub 网关](https://github.com/Muvon/octohub)
