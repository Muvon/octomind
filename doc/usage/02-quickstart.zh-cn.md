# 快速上手：Octomind CLI 智能体入门

安装 Octomind，选择它的模型从哪里来，然后启动一个交互式会话。接着学习日常工作中需要用到的那些命令。

## 两条命令起步

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

第一条命令安装二进制。第二条等价于 `octomind run`。首次交互启动、尚无任何配置时，它会询问从哪里获取模型：

| 选择 | 结果 |
|--------|--------------|
| Octomind hub（推荐） | 执行 `octomind login` 的浏览器登录，两个模型都保持 `octohub:auto`。费用从你预先购买的额度中扣除。 |
| 列表中的提供商 | 缺少密钥时以隐藏输入询问，保存到用户 `.env`，并让你选模型。 |
| `local` | 使用本机的模型服务器，默认 `localhost:11434`，除非设置了 `LOCAL_API_URL`。不要密钥，列出该服务器上的模型。 |
| 暂时跳过 | 原样写入默认配置（`octohub:auto`）。 |

环境中已有密钥的提供商排在最前。选好主模型后，设置向导会问压缩是否也用它；回答 `n` 可为压缩选更便宜的模型。在第一个屏幕按 Esc 等同于跳过。

负责检查智能体工作的程序 Besydr 使用自己的两个模型，默认是 `octohub:auto`，需要 hub。Octomind 会在第一次会话开始时下载 Besydr。如果你选择了自己的提供商，请在那之后再运行一次 `octomind configure`：它会问 `Set up Besydr's models now? [y/N]`，回答 `y` 会打开 Besydr 的设置。

随后启动时从一个 tap（智能体定义仓库）加载默认智能体 `assistant`。之后想换提供商或模型，运行 `octomind configure`。非交互运行（管道输入、`--format`、`--daemon`）会不经提示直接创建默认配置。

首次使用 tap 智能体会下载它的定义和依赖，因此需要网络。提示符出现后，让 Octomind 查看、解释、修改或验证你启动时所在目录的项目。

## 自带密钥

hub 是可选的。运行 `octomind configure`，选择提供商，输入密钥，挑选模型。手动设置密钥和模型见
[AI 提供商](04-providers.zh-cn.md#自带密钥)。

## 试第一个任务

在会话提示符处输入请求：

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind 可使用当前角色启用的工具。在请求文件编辑、shell 命令或委派之前，先查看当前工具；下载到的智能体定义决定你能用哪些：

```text
/mcp
```

## 常用会话命令

| 命令 | 用途 |
|---------|---------|
| `/help` | 列出会话命令 |
| `/info` | 显示会话、token 和费用详情 |
| `/status [agents\|monitors\|jobs]` | 显示后台活动 |
| `/model <provider:model>` | 切换会话模型 |
| `/image <path>` | 给下一条消息附加图片 |
| `/done` | 立即压缩会话（装有 Besydr 插件时同时启动经验提取） |
| `/clear` | 清屏 |
| `/copy [scope]` | 复制上一条回复，或 `assistant`/`user`/`all` |
| `/reply [N]` | 把较早的回复引用进提示词逐点作答；行首 `>` 挑选单行 |
| `/exit` | 退出会话；`Ctrl+D` 也可退出交互输入 |

例如查看会话用量、压缩会话然后退出：

```text
/help
/info
/status
/done
/exit
```

模型切换和图片附加示例见 [会话](05-sessions.zh-cn.md)。

## 选择角色或 tap 智能体

`octomind run` 的可选位置参数是一个标签：

- 像 `developer` 这样的名称启动已配置 tap 中同名的智能体，除非本地有同名 `[[roles]]` 条目；本地角色优先。
- 标签 `<namespace>:<variant>` 从私有 tap 启动变体，例如 `acme:reviewer`。tap 把智能体归入命名空间：`developer` 是命名空间 `developer` 的基础智能体，`acme:default` 是基础智能体 `acme`。不存在的变体是错误，会列出该命名空间的变体。要让智能体专精某一方面，通常是添加技能，而不是做变体：见 [技能还是变体](../integration/04-tap-system.zh-cn.md#技能还是变体)。

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

名称会优先匹配已配置的本地角色，没有匹配时则使用 tap 智能体。完整本地角色示例见 [角色](06-roles.zh-cn.md)，Octomind 如何查找一个名称见 [Tap 系统](../integration/04-tap-system.zh-cn.md)。

## 命名和恢复会话

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## 非交互运行

带 `--format` 时，`octomind run` 从 stdin 读取提示词，而不是打开会话提示符。文本用 `plain`，事件用 `jsonl`。位置参数是智能体标签，因此把提示词经 stdin 管道传入：

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

不带 `--format` 的管道 stdin 同样选择非交互模式，输出纯文本。空 stdin 是错误。

## 常见问题

**为什么启动需要网络？** Octomind 要从 tap 下载智能体定义，并可能安装它们的依赖。模型请求还需访问你的提供商。无头机器上登录失败时：

```bash
octomind login --no-browser
```

**为什么命令报告没有提供输入？** 非交互运行需要非空的 stdin 提示词：

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## 另请参阅

- [配置](03-configuration.zh-cn.md) — 自定义模型、角色、工具和限额
- [AI 提供商](04-providers.zh-cn.md) — 选择 Octomind hub 或配置提供商凭据
- [会话](05-sessions.zh-cn.md) — 管理交互式和持久会话
- [MCP 工具](07-mcp-tools.zh-cn.md) — 查看智能体能使用哪些工具
