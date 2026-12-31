# 监督器：完成检查、规划和循环提示现由 Besydr 提供

Octomind 不再内置监督器：完成检查、工具调用检查、计划、循环提示和经验现在都由 Besydr 插件提供。在配置版本 31 之前，这些工作以及对冗长工具输出的精简都是 Octomind 自身的一部分。**Besydr** 是一个独立的程序，Octomind 把它作为插件来运行。本页说明 Octomind 如何列出和启动这个插件、哪些事情 Octomind 仍然自己完成，以及旧设置迁到了哪里。

## 什么是插件

插件是这样一种程序：Octomind 向它发送事件（会话开始、每条提示词、工具调用前后、回合结束），并应用它给出的回答。插件协议在[插件](../integration/05-plugins.zh-cn.md)一页中说明，实现代码位于 `src/plugins/`。新配置中只列出了 Besydr 这一个插件。

## Besydr 做什么

Besydr 自己的文档介绍了它的各个部分，以及每一部分的开关和限制：

- [Mechanics](https://besydr.com/docs/mechanics)：完成检查、工具准入、大型工具输出的精简、计划管理器、循环和无进展提示、常驻规则，以及 `/info` 中额外显示的行。
- [Learning](https://besydr.com/docs/learning)：跨会话的经验和 `/learning` 命令。另请参阅[跨会话学习](13-learning.zh-cn.md)。
- [Configuration](https://besydr.com/docs/configuration)：Besydr 的全部设置，包括它使用的模型。

配合 Octomind 使用时，Besydr 是免费的，不需要任何许可证。

## Octomind 如何列出和启动插件

新配置在根键 `plugins` 中有一个条目。它是一个内联表，因此这个键要写在 `config.toml` 的第一个 `[table]` 表头之上：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` 表示 Octomind 会启动 `besydr connect`，并通过标准输入和标准输出与它通信。这条命令会接入你所有客户端共享的 Besydr 服务器；如果服务器没有运行，它会先把服务器启动起来。
- 如果没有安装 `besydr` 程序，Octomind 会在第一次使用时，从 `install_manifest` 指定的已签名发布版本中下载它。该发布版本必须用 `install_key` 签名，否则不会安装任何内容。Octomind 从不自行更新这个程序。
- 提供商密钥：Besydr 会读取 `octomind login` 保存的 Octomind hub 密钥，因此已经登录的用户不需要做任何设置。没有这个登录时，它的两个模型需要另一个提供商和密钥：运行 `octomind configure`，选择你的提供商，并对关于 Besydr 的问题回答 `y`。在此之前 Besydr 处于关闭状态，不发送任何模型请求，并且每个会话开始时都会说明缺了什么。

版本 32 之前编写的配置，会在 Octomind 升级它时获得这个条目，除非其中已经列出了名为 `besydr` 的插件。

## 关闭插件

在 `besydr` 条目中添加 `enabled = false`，或者删除该条目。这样 Octomind 就只作为一个普通的智能体循环运行。现在已经没有 `supervisor.enabled` 开关了。没有列出的插件，或者设置了 `enabled = false` 的插件，什么都收不到。

如果只想关闭 Besydr 的某个部分（例如精简或学习），请修改 Besydr 自己的配置文件，而不是 Octomind 的配置文件。

## 没有插件时 Octomind 做什么

无论有没有插件，Octomind 仍然会运行以下功能：

- 智能体循环、工具和 MCP 服务器、会话以及费用核算；
- 对长对话做压缩，包括 `/done`；
- 执行 `.agents/guardrails.toml` 中的规则（参见[护栏](18-guardrails.zh-cn.md)）；
- 保存和显示计划（`/plan`）。智能体没有修改计划的工具，计划由插件创建和推进；
- 状态行：智能体在每个回复末尾附上一行隐藏内容来报告自己的状态，Octomind 读取这一行，并在显示之前把它去掉；
- 对失控工具循环的强制停止：如果连续 `max_identical_rounds` 个工具轮次（默认为 `10`）都只是在重复自上一次出现新结果以来已经见过的调用和结果，当前回合就会结束，并给出一条指明重复调用的提示。设为 `0` 可关闭这一停止机制。它是 `config.toml` 的根键，`-c max_identical_rounds=0` 只对这一次运行设置它；
- Octomind 自己的规则：决定一个请求激活哪个技能和哪项能力、委派的任务交给哪个智能体，以及压缩时总结哪些工具结果。

对于技能激活、能力激活和压缩，Octomind 可以请插件做出判断。如果插件没有回答，就以规则本身得出的结果为准。自动匹配智能体时不会请求插件判断。参见[插件：judge](../integration/05-plugins.zh-cn.md#judge)。

没有插件时，就没有完成检查、工具准入检查、跨会话学习、工具输出精简，也没有计划管理器。

## 插件不工作时

如果插件没有回应某个事件，Octomind 会在缺少这个回答的情况下继续运行，并把一条通知排入队列。忙碌的插件不会被当作已经失效：插件在处理回答时会告知 Octomind，Octomind 会继续等待，最长一小时。连续三个事件没有得到回答后，插件会暂停 30 秒，之后在下一个事件到来时重试。每次重试失败，暂停时间都会翻倍，最长为 10 分钟；只要有一个事件得到回答，暂停状态就解除，并显示通知 `plugin 'besydr' answers again`。已经关闭的连接会在下一个事件之前重新建立。完全无法启动的插件在当前会话中保持停用，下一个会话会再次尝试。

只有当标准错误是终端、并且输出格式不是 `jsonl` 时，Octomind 才会把这类通知打印到标准错误。对于暂停或无法启动的插件，在不显示通知的场合也会有报告：`octomind run` 会把这条通知作为错误打印到标准错误，即使使用了 `--format jsonl` 或把标准错误重定向到了文件也是如此；ACP 和 WebSocket 服务器则把同样的一行写入它们的日志文件。在插件重新回应之前，会话会在没有它的情况下继续进行。

## 旧设置迁到了哪里

配置版本 32 从 `config.toml` 中删除了 `[supervisor]` 表（连同它的所有子表）和 `[decision]` 表。这些设置现在位于 Besydr 的配置文件中，参见 [Besydr 的配置页面](https://besydr.com/docs/configuration)。

Octomind 升级配置时，会把删除掉的表原样保存到 `config.toml` 所在文件夹下的 `besydr-carry/supervisor.toml`。Besydr 在第一次运行时读取这个文件一次，并把对应的设置接收到自己的配置文件中。同一次升级还会迁移另外两个值：

- `supervisor.max_identical_rounds` 变为根键 `max_identical_rounds`。
- `supervisor.enabled = false` 变为 `besydr` 插件条目上的 `enabled = false`。

像 `-c supervisor.gate.enabled=false` 这样的命令行覆盖项，现在已经不再对应任何 Octomind 设置。`[decision]` 模型也取消了，`octomind evaluate` 命令随之一起移除：Octomind 没有自己的评估模型，判断由 Besydr 来回答。

Octomind 此前学到的经验，会由 Besydr 在第一次运行时导入。

## 另请参阅

- [跨会话学习](13-learning.zh-cn.md)
- [护栏](18-guardrails.zh-cn.md)
- [token 效率](16-token-efficiency.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)