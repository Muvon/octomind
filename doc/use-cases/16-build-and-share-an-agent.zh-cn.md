# 给团队一个可复用的发布审查智能体

把发布审查智能体打包成 tap（存放智能体的文件夹或 Git 仓库），让团队的每一次发布审查都跑同一份清单。全团队都安装它，清单里包括上线和回滚的细节。

## 问题

某位队友知道哪些发布细节重要，但这些知识只存在于其提示词和评审意见里。其他人请求发布审查，得到的清单各不相同，
缺少上线或回滚细节。把审查方法放进一个人人可安装的具名智能体，同时让各团队的产品名留在共享清单之外。

## 你将搭建什么

- 用 `octomind tap init` 做 [tap 脚手架和注册](../integration/04-tap-system.zh-cn.md)。
- 一个按名称调用的[智能体清单](../integration/04-tap-system.zh-cn.md)。
- 使用 `{{ENV:TEAM_PRODUCT}}` 的[清单环境输入](../integration/04-tap-system.zh-cn.md)。
- 用同一智能体的[交互式和管道会话](../usage/05-sessions.zh-cn.md)。
- 通过 GitHub 或本地目录做 [tap 分发和移除](../integration/04-tap-system.zh-cn.md)。

## 前置条件

在 macOS 或 Linux 上使用 Bash。检查 Octomind 和现有登录：

```bash
octomind --version
octomind login
octomind config --validate
```

tap 初始化需要 Git，并从内置的 `muvon/tap` 下载脚手架。脚手架的校验器可能需要 Bash 和支持 TOML 的 Python。开始前先检查：

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

该检查需要 Python 3.11 或更新版本。首次下载脚手架需要网络访问。要通过 GitHub 分享，先在浏览器中登录 GitHub 账号，
按其[创建仓库说明](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)操作。
本地编写步骤不需要 GitHub 令牌。

## 步骤

### 1. 在你的账号名下创建 tap

在存放项目的父目录中运行。在提示处输入你的 GitHub 用户名。`release-kit` 是 tap 的仓库短名；
`release-reviewer` 是第 2、3 步创建的智能体。这些是你正在创建的资源，不是已经存在的公开 tap。

该命令创建 `./octomind-release-kit`，校验渲染出的脚手架，初始化它的 Git 仓库并在本地注册。它在
`agents/release-reviewer/default.toml` 生成一个起步智能体。在输出中找到该目录和智能体名称。

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. 确定智能体放在哪里

起步智能体是 tap 内的 `agents/release-reviewer/default.toml`。目录 `release-reviewer` 是智能体的命名空间
（它的技能和变体共用的名称）。文件 `default.toml` 是它的基础智能体，所以你运行的标签是 `release-reviewer`。
发布审查相关的技能放在 `agents/release-reviewer/skills/` 下。能力、依赖安装器、工作流和 Agent Plugin 各有
自己的顶层目录。本智能体只需要清单，因为发布说明由你在对话中提供。

替换之前先查看生成的起步文件：

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. 保存发布审查方法

用下面这份完整清单替换 `octomind-release-kit/agents/release-reviewer/default.toml`。首次运行智能体之前就保存，
让最初的缓存副本包含你的指令。

`Title` 和 `Description` 注释行在人们搜索智能体时描述它。Octomind 把第一个角色的 `name` 设为来自目录的标签，
所以你写的名称要与路径保持一致。

`TEAM_PRODUCT` 是非机密输入。替换会把它的值直接写进提示词，不要用这个字段放凭据。省略模型配置档，让每个安装者自选模型。

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. 提供产品输入并启动智能体

首次运行使用示例产品值。每位队友可以导出不同的值而无需编辑 tap。同一输入出现在欢迎消息里，让你在发请求前就能看到替换结果。

如果变量没有设置，Octomind 可能向你询问值并保存到当前目录的 `.env`。先导出它，也能避免管道运行时的输入提示。
使用不含 TOML 定界字符的简单文本。

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. 演练审查方法

输入这份故意不完整的发布说明。等审查结果出来后再输入 `/info` 和 `/exit`。

预期会出现要求的四个标题，以及针对缺失的上线、验证和回滚证据的提问。要求的结论是 `Needs details`。
这些是提示词的验收标准，不是模型输出的保证。`/info` 让你确认当前角色是 `release-reviewer`。

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. 检查输入能否独立于清单变化

用另一个产品名和完整的说明再做一次审查。模型应在同样的标题下评估所给证据。它不应声称自己执行过分阶段上线或回滚演练。

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. 发布清单并在另一台机器安装

在 GitHub 上，用第 1 步输入的账号创建名称恰好为 `octomind-release-kit` 的仓库。按 GitHub 的
[文件上传说明](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository)，
把你的 `agents/release-reviewer/default.toml` 按同样的相对路径放进去。保存仓库改动。这一个清单就足够该智能体使用；
它不引用脚手架文件。

本例使用公开仓库。在另一台装好并登录了 Octomind 的机器上，输入发布者的用户名并安装。安装器把 `user/release-kit`
映射到 GitHub 上的 `user/octomind-release-kit`。

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. 试用完后移除安装

先退出会话。在设置了 `TAP_OWNER` 的同一个 shell 中移除 tap 并查看注册列表。移除本地 tap 会保留源目录。
移除 GitHub tap 会把克隆留在磁盘上。两种操作都不清除缓存的智能体清单，所以仅移除注册并不能说明该标签已无法运行。

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## 验证是否生效

在编写用的机器上保持本地 tap 注册。如果第 8 步移除了它，先用
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` 恢复。然后发一个小审查：

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

应看到四个审查标题、缺失的细节和 `Needs details`。通过交互式欢迎消息单独确认产品替换。
在另一台机器上用同样输入做对比，检查共享行为是否一致。

## 技能还是变体

一个智能体覆盖一整个工作领域，并亲自完成工作。领域内的专长（某个流程、格式、司法辖区、平台）是该智能体命名空间下的技能。
这是默认做法，社区 tap 就是这样建的：36 个基础智能体、数百个归属命名空间的技能，没有变体。

变体（`<namespace>:<variant>`）是例外。它用于私有 tap，且只在技能做不到时使用。按以下顺序提问来选择：

1. 智能体是否需要针对某个流程、格式、司法辖区或平台的额外指令？写技能。
2. 是否需要在基础智能体之上增加工具？写一个在 frontmatter 中用 `capabilities:` 带来这些工具的技能。
3. 是否需要自己的系统提示词和身份、自己的一套能力（更少或不同的工具）、自己的模型或自己的安全规则？写变体。

两者的目录布局见 [Tap 系统](../integration/04-tap-system.zh-cn.md#技能还是变体)。

## 变化用法

- **本地分享**。把 tap 目录交给队友。队友用 `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`
  注册即可，无需发布。
- **换用模型**。给 run 命令加 `-m octohub:auto`，或按 tap 指南配置只写名称的 `[taps]` 模型映射。
  清单中显式指定了角色模型时，优先于该映射。
- **另一个工作领域**。把方法复制到新的 `agents/<name>/default.toml`，把显式角色名改为一致，并提供适合你团队领域的清单。
- **专长**。在 `agents/release-reviewer/skills/<skill>/SKILL.md` 添加归属技能；它对基础智能体和命名空间的所有变体生效。
- **变体**。只在技能做不到时（见上）：添加 `agents/release-reviewer/strict.toml`，它是自成一体的完整清单。
  用 `octomind run release-reviewer:strict` 启动；`octomind run release-reviewer` 仍启动基础智能体。

## 故障排查

**初始化拒绝目标目录**。用 `--dir ./release-kit-draft` 选一个空目录，或使用现有的 tap 目录。初始化拒绝非空目录和已注册的 tap ID。

**修改后仍运行旧提示词**。标签有单独的清单缓存，即使是本地软链接也一样。只删除
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml`，然后开新会话。
单独设置 `cache_ttl_hours = 0` 仍会在后台刷新期间返回过期的缓存内容。

**产品输入不对，或运行时提示输入**。在启动的 shell 中导出 `TEAM_PRODUCT`。检查用户级或项目 `.env` 中是否有后续赋值，
它可能覆盖导出值。显式设为空的环境变量会被当作空输入接受，不会触发提示。

**GitHub 安装找不到智能体**。检查 `octomind-` 仓库前缀和确切的 `agents/release-reviewer/default.toml`
路径。其他 tap 可能遮蔽同名智能体，清单缓存也可能保留早先的解析结果。再次修改提示词前，先查看 `octomind tap` 和该标签缓存的清单。

## 另请参阅

- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [会话](../usage/05-sessions.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [环境变量](../reference/04-environment-variables.zh-cn.md)
