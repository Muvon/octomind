# 跨会话学习：跨越会话的智能体记忆

跨会话学习把你给智能体的纠正和规则存成经验条目，并把适合后续请求的条目加入它的上下文。Octomind 本身不再做这件事，而是由 Besydr 插件
提供。本页说明如何获得它、如何关闭它，以及相关设置去了哪里。

## 来自哪里

Besydr 是一个独立程序，Octomind 以插件方式运行它。新配置会在根键 `plugins` 中列出它，程序尚未安装时，
Octomind 在首次使用时下载。Octomind 如何列出并启动插件、插件失败时会怎样，参见 [Besydr 插件](14-supervisor.zh-cn.md)。

Besydr 默认开启学习。存储什么、经验如何提取、召回和淘汰，以及如何查看它们，见 Besydr 自己的页面：

- [Learning](https://besydr.com/docs/learning)：经验种类、范围、存储、召回、保留和生成的规则。
- [Configuration](https://besydr.com/docs/configuration)：`[learning]` 和 `[learning.evolution]` 设置。

## 命令

连接 Besydr 后，插件会在会话中注册 `/learning`，带子命令 `list`、`show`、`delete`、
`clear` 和 `evolution`。它们列在上面的 Besydr 页面上。没有插件时，Octomind 没有 `/learning`
命令，隐藏命令 `octomind distill` 也已移除。

经验提取仍然随着你的会话进行：`/done` 让 Octomind 压缩对话，Octomind 在压缩任何内容之前会告知插件。

## 关闭它

如果只想关闭学习功能，请在 Besydr 配置文件中设置 `[learning] enabled = false`。如果要完全关闭 Besydr，
请在 `config.toml` 里它的 `plugins` 条目上设置 `enabled = false`，或删除该条目。没有插件时，Octomind
不会自行跨会话保留任何内容。

## 设置去了哪里

自配置版本 32 起，`[supervisor.learning]` 表已从 `config.toml` 中移除。Octomind 升级配置时，会把移除的表原样保存到
`config.toml` 所在文件夹的 `besydr-carry/supervisor.toml`。Besydr 首次运行时读取该文件一次，把匹配的设置
接收进自己的配置文件。

Octomind 以前学到的经验由 Besydr 在首次运行时导入。此后这些经验保存在 Besydr 的数据目录中。

## 另请参阅

- [Besydr 插件](14-supervisor.zh-cn.md)
- [技能](15-skills.zh-cn.md)
- [护栏](18-guardrails.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
