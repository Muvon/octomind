# 为一个陌生的代码库建立有源码依据的地图

本文带你为一个陌生的代码库建立一张有源码依据的地图，从入口点和状态归属一直梳理到测试和一条具体的执行路径。

## 要解决的问题

你加入了一个团队，手上是一个遗留代码仓库，并且需要在弄清它整体怎样拼合之前就做出改动。README 描述了产品本身，却没有告诉你请求从哪里进来、状态归哪段代码所有，也没有说明哪些测试是要紧的。你可以借助一段持久的对话，从文件树一步步走到一条具体的执行路径上，同时把源码给出的证据和猜测分开。

## 你将搭建什么

- 在 `AGENTS.md` 里写[项目指令和模板变量](../usage/03-configuration.zh-cn.md)。
- 用 `octomind vars` 做[变量检查](../reference/01-cli-reference.zh-cn.md)。
- 一个带[本地文件读取工具](../usage/17-local-tools.zh-cn.md)的[自定义角色](../usage/06-roles.zh-cn.md)。
- 用 `/context` 和 `/info` 做[上下文与模型检查](../reference/02-session-commands.zh-cn.md)。
- 一个在熟悉项目期间可以随时恢复的[有名字的会话](../usage/05-sessions.zh-cn.md)。

## 前提条件

请在 macOS 或 Linux 上使用 Bash，并在你想要理解的那个仓库的根目录下操作。仓库里必须已经有被 Git 跟踪的源文件和一个 `README.md`。先检查工具和登录状态：

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

开始之前，确认一下代码检出和 README 都没有问题。`git ls-files` 应当打印出源文件路径：

```bash
git status --short
git ls-files
test -s README.md
```

把这个仓库的内容发送给已配置的提供商，需要你事先得到许可。如果使用本地提供商的方案，请先按照[把私有代码留在本地模型会话里](18-private-code-with-local-models.zh-cn.md)完成设置。下面的演练使用你现有的 Octomind 配置和凭据。

## 步骤

### 1. 查看 Octomind 能收集到哪些上下文

在仓库根目录运行变量命令。`{{README}}` 来自工作目录里的 `README.md`。`{{GIT_TREE}}` 是根据 Git 跟踪的文件清单生成的；它不包含未被跟踪的源文件，也不包含它们的内容。

展开后的视图里应当能看到你的 README 文字和认得出的已跟踪路径。如果发现目录不对或者 README 是空的，请先解决再继续。

```bash
octomind vars
octomind vars --expand
```

### 2. 保存熟悉项目用的指令

把下面这段内容保存到 `<repository-root>/AGENTS.md`。如果这个文件已经存在，请在编辑器里把这段内容追加进去，同时保留团队原有的指令。要在打开新会话之前就保存好。

Octomind 在会话开始时把 `AGENTS.md` 作为一条指令消息加载进来，并展开其中的变量。把目标和证据规则写在这里，就不必在每个问题里反复说明。需要明白的是，这些指令只是在引导模型，并不能强制形成一道文件系统权限边界。

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. 给角色提供读取源码的方法

创建 `<repository-root>/.agents/tools/read_project_file`。这个包装脚本会先检查路径是否被 Git 跟踪，然后才读取它，并加上行号方便引用。它唯一的参数是一个相对于项目根目录的路径。

这个工具只用来读源码文本。巨大的生成文件或二进制文件对熟悉项目没有什么帮助。这个包装脚本只是一个方便的阅读器，并不是安全沙箱，因为被跟踪的符号链接可能指向别处。

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. 保存一个按证据做解释的角色

先找到当前生效的配置目录。下面这条命令同时处理默认数据目录和显式设置了 `OCTOMIND_CONFIG_PATH` 两种情况。请在接下来要运行其余命令的那个 shell 里执行它：

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

把下面这份完整的角色声明保存到打印出来的 `onboarding.toml` 路径。请使用一个新文件；如果已经有同名文件，就在同一目录里另选一个没有用过的 `.toml` 文件名。Octomind 会把这些文件和主配置合并起来。`core` 是 Octomind 内置的服务器。角色至少需要一个 MCP 服务器，否则 Octomind 不会为它列出任何工具，包括你的本地工具。

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. 打开一个有名字的会话并查看它的初始上下文

先校验合并后的配置，然后启动会话。第一次做演练时请用一个新的名字：

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. 检查智能体实际收到了什么

下面的命令要一条一条单独输入。`/info` 会显示 `onboarding` 角色、模型和会话名称。`/context user` 里应当包含展开后的指令，包括 README 的内容和已跟踪的文件树。`/mcp full` 里应当有 `read_project_file`，并带一个必填的字符串参数 `path`。

`/context` 显示会话已经持有的消息。它不读取任何文件。

```text
/info
/context user
/mcp full
```

### 7. 先要一张最小而有用的仓库地图

先做定位，而不是让智能体去解释每一个文件。发送下面这条消息，然后等它回答。你想要拿到的是接下来可以去查看的三个路径，并且清楚地区分哪些是 README 的说法、哪些是源码能够证明的。

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. 沿着一条执行路径走下去，并对解释提出质疑

下面的问题要一次发一个，每个都等到回答之后再发下一个。第一个问题缩小范围；第二个检查一个概览里常常漏掉的分支；第三个把解释和测试联系起来。

答案由仓库本身决定。不要接受凭空编造的文件名，当这个会话只是读过测试源码时，也不要接受“测试通过了”这样的说法。

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. 保存停下来的位置并恢复

让智能体在对话里给出一份简明的交接说明，然后退出。要等交接说明生成完，再输入 `/exit`：

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

在同一个仓库根目录下恢复。恢复时如果省略角色，会保留会话里保存的角色：

```bash
octomind run --resume legacy-map
```

## 验证它确实有效

在恢复后的会话里，检查它的身份信息和记录下来的工具结果：

```text
/info
/context tool
```

应当能看到会话 `legacy-map`、角色 `onboarding`，以及之前讨论中的文件读取结果。针对你选定的那条路径追问一个问题，原来的交接说明应当仍然在对话里。在依据这段解释做出改动之前，请在编辑器里把其中引用的某一行和实际文件核对一下。

## 变体

- **换一个子系统**。运行 `octomind run onboarding --name billing-map`，把注意力放到另一个操作上。需要注意，使用一个已经占用的名字会恢复原来的对话，而不是开启一段空白对话。
- **缩短启动时的上下文**。当已跟踪的文件树太大时，在 `AGENTS.md` 里保留 README，去掉 `{{GIT_TREE}}`。然后在第一个问题里提供一小组相关的路径。
- **回到最近的工作**。在同一个工作目录下运行 `octomind run --resume-recent`，或者只写 `octomind run --resume` 打开交互式选择器。

## 故障排查

**文件树是空的，或者缺了某个文件。**`{{GIT_TREE}}` 使用的是 `git ls-files`。请确认你处在想要的那个代码检出里，并且该文件已经被跟踪。未跟踪的文件需要另外提供；那个读取工具同样要求路径已被跟踪。

**新的指令没有出现**。把 `AGENTS.md` 保存在会话工作目录的根目录下，然后启动一个全新的有名字会话。不要以为编辑这个文件会改写已经存在的对话。请用 `/context user` 核实实际加载的文字。

**智能体读不到源码**。查看 `/mcp full`，检查包装脚本是否有可执行权限位，并确认 `onboarding` 角色仍然引用着随发行版提供的 `core` 服务器。要区分两种情况：根本没有发起工具调用，和发起了调用但因为请求的路径未被跟踪而失败。

**解释听起来很肯定，却缺少证据**。让智能体去读它引用的文件，并引出相关的那几行。README 描述的是设计意图中的行为，测试代码描述的是一条断言；两者都不能证明当前实际运行的结果。没有依据支撑的结论，请留在交接说明的未决问题里。

## 另请参阅

- [配置](../usage/03-configuration.zh-cn.md)
- [命令行参考](../reference/01-cli-reference.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [本地工具](../usage/17-local-tools.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [会话](../usage/05-sessions.zh-cn.md)
