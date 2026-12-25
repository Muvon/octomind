# 用 Ollama 让私有代码留在本地模型会话中

用 Ollama 配置本地模型会话，让私有代码留在你的机器上，并让任何切换到云端模型的操作都是显式的。

## 问题

你需要有人帮你理解私有代码，但团队不允许把它发给托管模型。你也可能希望日常讲解用自己的机器，而不是付费 API。
选一个看起来像本地的模型名并不够：端点、内部的模型请求，以及之后是否切换到云端角色，全都有影响。

## 你将搭建什么

- 通过显式的本地 `OLLAMA_API_URL` 做 [Ollama 提供商路由](../usage/04-providers.zh-cn.md)。
- 一套[隔离配置](../usage/03-configuration.zh-cn.md)：一个本地主模型、一个用于压缩（缩短很长的对话）的本地模型，并关闭 Besydr 插件。
- 为私有和公开对话做[按角色的模型选择](../usage/06-roles.zh-cn.md)。
- 给本地编写的智能体做 [tap 模型映射](../integration/04-tap-system.zh-cn.md)。
- 用 `-m` 和 `/info` 做[运行时覆盖和查看](../reference/02-session-commands.zh-cn.md)。

## 前置条件

在 macOS 或 Linux 上使用 Bash。检查 Octomind、后面云端示例用到的现有登录，以及配置本教程用到的工具：

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

按 [CLI 文档](https://docs.ollama.com/cli)安装 Ollama，并下载一个你机器能跑的模型。请选择存储在本地的模型，而不是云端模型。
检查已安装的命令和服务器的模型列表：

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

最后一条命令应返回包含你所选模型的 `models` 数组，见 Ollama 的
[列出模型 API](https://docs.ollama.com/api/tags) 文档。模型可用性、内存需求和支持的特性取决于你的安装。
下面你会输入实际安装的名称，而不是在这里下载一个写死的模型。tap 启动还需要 Git，以及首次下载内置兜底 tap 所需的网络访问。

## 步骤

### 1. 关闭 Ollama 的云端功能

按 Ollama 的[禁用云端说明](https://docs.ollama.com/faq)处理现有服务并重启。确认日志包含
`Ollama cloud disabled: true`。该设置必须到达 Ollama 服务器进程，而不仅是 Octomind。

如果你手动运行服务器，先停掉现有实例，再在单独的终端中启动下面的命令。让它保持运行，回到原来的终端继续：

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. 选择已安装的模型和本地端点

按 `ollama ls` 列出的名称原样输入模型名，不带 `ollama:` 提供商前缀。shell 会为 Octomind 加上前缀。
例如 `ollama:glm-5.3` 出现在提供商指南中，但只有你的服务器真能托管该模型时才可用。选你已经有的模型。

默认情况下，`ollama:` 模型把请求发到 `https://ollama.com/v1/chat/completions`，也就是 Ollama 的云端。请自己设置本地 Chat
Completions 接口的完整 URL。Ollama 在 [OpenAI 兼容性](https://docs.ollama.com/api/openai-compatibility)中说明了该 API。

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. 为这些会话创建单独的配置

在私有仓库之外新建一个实验目录。当指定的配置目录中没有 TOML 文件时，Octomind 会生成完整的默认配置。
现有登录仍然可用，因为这里只改配置位置，不改数据目录。

首次校验生成并检查默认值，不发送任何代码提示词。保持这个 shell 打开，后续命令用到它的环境变量。

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. 保存模型路由配置

把下面完整的覆盖文件保存到 `octomind-private-lab/settings/privacy.toml`。它与生成的 `config.toml` 合并。
下一步会在任何对话开始前，把示例本地名称换成你实际的选择。

主模型和压缩模型都留在本地。Besydr 插件被关闭：它用自己的模型（默认是 `octohub:auto`，即云端的 Octomind hub）发起模型调用，并把会话文本发给它们。
私有角色有自己的模型表；公开角色使用 Octomind hub。服务器引用为空、自动激活关闭，使本示例专注于粘贴进来的文本。
在这个新目录中启动，不带项目本地工具和指令。

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. 换上你的本地模型并确认端点

这个小脚本替换覆盖文件中的每一个示例本地模型。用 JSON 字符串加引号，对普通模型标识符也能得到合法的 TOML 基本字符串。
它只写 `settings/privacy.toml`。

同时保存一份带显式端点的项目 `.env`。Octomind 在导出值之后加载用户级 `.env`，最后加载项目 `.env`。
项目里的赋值可防止旧的用户级端点把本会话引向别处。

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. 粘贴私有代码前先验证本地回答

请使用一个全新的会话。`-m` 指定本次运行的主模型。压缩仍使用你刚刚保存的覆盖文件中的模型。

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

请把下面的内容逐条输入。`/info` 应当显示你的 `ollama:` 模型和 `private_review` 角色。请先用这个无害的样例试一试，并在收到回复之后再查看一次。
正确的解释是该切片排除了最后一项。

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. 给 tap 智能体应用只写名称的映射

创建你自己的本地 tap 目录，把下面清单保存到
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`。这个智能体由你创建的文件提供，
并不假定内置 tap 中存在。

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

该角色没有 `[roles.model]`，所以由 `privacy.toml` 中的 `[taps]` 条目选择它的主模型。`PRIVATE_WORKSPACE` 是一个非机密的
标签，Octomind 在加载清单时填入。

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. 运行映射后的智能体

把目录注册为本地 tap。`tutorial/private-notes` 只是本例中的本地注册名；不需要远程仓库。
在得到的会话中用 `/info` 检查，然后 `/exit` 再继续。

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. 云端工作放在全新的公开对话中

在空的 `public` 目录中、用新进程和新会话运行云端角色。绝对配置路径仍指向你的实验设置。不要用云端覆盖恢复私有对话：
它的历史可能被发给新提供商。

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## 验证是否生效

开一个新的本地对话，在一个无害请求前后分别查看：

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

应看到你选的 `ollama:` 模型。在另一个终端中，`ollama ps` 应显示模型已加载到你的服务器上。确认
`settings/privacy.toml` 给主模型和压缩指定了同一本地提供商，并禁用了 `besydr` 插件条目。`/info` 报告的是主会话模型；
它不是对每个内部请求的审计，也不证明零网络流量。这套配置控制模型路由，而不是操作系统的网络权限。

## 变体

- **换另一个已安装模型**。在覆盖文件的四处都改本地模型名。只用 `-m` 改主模型不会更新压缩模型。
  选特性和上下文大小满足工作需要的模型。
- **让 Besydr 也用本地模型**。Besydr 的模型在它自己的配置文件中设置，不在 Octomind 里：`[model] name` 和
  `[decision] model`（见 [Besydr 的配置](https://besydr.com/docs/configuration)）。在去掉 `plugins` 覆盖之前，
  把两者都指向 `ollama:` 模型，并运行 `besydr config`，它会打印 Besydr 将使用的模型。
  Octomind 自身的设置并不控制 Besydr 把文本发到哪里。
- **纯私有配置**。删掉 `public_brief` 角色声明及其嵌套表即可省去云端示例。压缩模型保持本地。
- **恢复常规设置**。新 shell 中没有导出的配置路径。在当前 shell 中，下次运行前执行
  `unset OCTOMIND_CONFIG_PATH` 即可回到默认配置位置。

## 故障排查

**请求发到了云端端点**。检查项目和用户级 `.env` 赋值、完整的 `OLLAMA_API_URL`，以及 Ollama 服务器的
cloud-disabled 日志。改完设置后重启服务器。

**模型缺失或请求时失败**。把确切名称与 `ollama ls` 对照。配置校验不加载模型权重，也不证明 API 兼容。
查看 Ollama 日志、可用内存，以及模型支持的上下文和结构化输出特性；压缩请求可能需要比基础文本补全更多的能力。

**tap 映射似乎被忽略**。清单中显式指定的角色模型优先于 `[taps]`；`-m` 优先于两者。示例清单有意省略角色模型。
如果你在首次运行之后改过清单，请按照 tap 指南中的缓存步骤，检查该标签缓存下来的清单。

**第一次本地回复正常，后续请求用了别的模型**。检查压缩模型名称、角色覆盖、所选配置目录，以及 `besydr` 插件条目是否禁用。
绝不要用 `/model` 把私有对话切到云端提供商。公开工作请在不含私有指令和文件的全新对话中开始。

## 另请参阅

- [提供商](../usage/04-providers.zh-cn.md)
- [配置](../usage/03-configuration.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [压缩](../usage/08-compression.zh-cn.md)
- [Besydr 插件](../usage/14-supervisor.zh-cn.md)
