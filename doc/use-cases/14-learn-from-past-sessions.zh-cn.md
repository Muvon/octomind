# 把项目纠正带到下一个会话

把项目纠正存为持久经验，Besydr 插件会自动把它们加到日后 Octomind 编程智能体会话的相关工作中。新配置默认列出 Besydr。

## 问题

你周一纠正了智能体的做法，周五开启新会话，同样的错误又出现了。旧对话里有那条纠正，新请求里没有。你需要一份持久的规则记录，以及一种方法来确认开始相关工作时这份记录是否真的到达了模型。

## 你将搭建什么

- [跨会话学习](../usage/13-learning.zh-cn.md)，由 Besydr 插件提供：经验的提取、存储和召回。参见 [Besydr 的学习页面](https://besydr.com/docs/learning)。
- 用于提取和查看记录的 [`/done` 和 `/learning`](../reference/02-session-commands.zh-cn.md)。插件连接时才有 `/learning`。
- 一个独立的[配置目录和本地角色](../usage/03-configuration.zh-cn.md)，让练习可重复。

## 前置条件

在 macOS 或 Linux 上使用 Unix shell，以及 Python 3.11 或更新版本。你需要已安装的 Octomind 二进制和现有登录。本练习使用 `octohub:auto`，不需要外部记忆 MCP 服务器。

```bash
octomind --version
octomind login
python3 --version
```

已有登录会提示你已经登录。提取完成前请保持终端和会话打开；`/done` 只是安排后台工作，不会等待每个记忆操作完成。

## 步骤

### 1. 创建身份稳定的项目

限定范围的经验使用仓库根目录的文件夹名（仓库外则用工作目录自身的名字）和角色名。两个会话都使用同一目录和角色。本练习中不要把规则写进 `AGENTS.md`：那样启动时也会提供它，召回实验就无法分辨来源。

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 确认 Besydr 已连接且学习已开启

Octomind 不再自己学习；由 Besydr 插件完成。新配置会列出它，因此这里无需开启任何东西。检查生成的配置是否列出该插件，且其条目没有 `enabled = false`：

```bash
grep besydr .octomind-config/config.toml
```

如果没有安装 `besydr` 程序，Octomind 会在首次使用时下载它。Besydr 读取 `octomind login` 存下的 Octomind hub 密钥。Besydr 自身配置默认开启学习（`[learning] enabled = true`），其生成规则（`[learning.evolution]`）也默认开启，它们把经验变成技能和护栏；参见 [Besydr 的配置](https://besydr.com/docs/configuration)。要让本练习只涉及经验，在那里设置 `[learning.evolution] enabled = false`。

保存 `.octomind-config/90-learning.toml`。这些完整的覆盖表会与生成的配置合并。

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

验证后启动第一个会话。角色是本地的，上面已显式定义；不需要开发 tap。

```bash
octomind config --validate
octomind run memory_demo
```

### 3. 把纠正表述为持久的用户规则

把第一行作为一条消息发送并等待回复，然后发送第二行。规则点名了本仓库，让提取器有项目范围的依据。简短经验需要逐字的真实用户引文和单独的支持性核验；智能体自己的建议不会成为用户规则。

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. 完成任务并检查提取结果

收到回复后输入 `/done`。Octomind 压缩对话，并在移除任何内容之前通知 Besydr 插件；随后 Besydr 开始在后台提取经验。

后台工作完成后再次使用 `/learning list`。也可能没有新记录：提取会拒绝缺乏依据或不可复用的内容。不要把命令返回当作经验已存储的证明。

```text
/done
/learning list
```

在未过滤的列表中找到新规则。下面的示例查看第 1 行；如果你的规则在别处，请换成当前未过滤列表中的行号。`show` 会重新加载未过滤列表，因此过滤后的行号并不可靠。查看规则正文、文件路径、范围、来源会话和证据句柄。

```text
/learning list
/learning show 1
```

### 5. 在磁盘上找到记录

查看过已存规则后退出会话。请先等提取完成：会话正常结束时 Besydr 也会提取，但突然关闭终端可能让客户端在上报结束前就终止。

```text
/exit
```

在 macOS 和 Linux 上，Besydr 默认数据目录是 `~/.local/share/besydr`。本练习中，限定范围的经验位于 `learning/octomind-learning-demo/memory_demo/` 下；全局经验位于 `learning/_/` 下。`BESYDR_DATA_DIR` 可移动 Besydr 的数据目录。这里使用的 `OCTOMIND_DATA_DIR` 和配置路径覆盖不会移动它。

运行下面的命令打印实际目录和热 Markdown 记录路径，无需猜测生成的文件名：

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", os.path.expanduser("~/.local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. 开启新会话并观察召回

在同一目录、使用同一导出的配置路径启动。不要用恢复参数：实验需要一个新对话。此时同一项目和角色可以检索到已存的限定范围记录。

```bash
octomind run memory_demo
```

询问同一项工作，但不要重复规则本身。回答应保留 `customer_label`，除非明确要求改名。然后查看 `/info`：Besydr 连接时，它会多列几行，显示 Besydr 在本会话中做了什么。

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. 区分已存记录与被召回记录

`/learning list` 显示的是存储。召回是另一回事：在你的每个请求之前，Besydr 挑选经验并加入智能体的上下文。经验按与你请求的语义相似度排序。当嵌入模型尚未加载或相关性检查关闭时，会话的第一个请求也可能使用搜索关键词。每个新集合会替换前一个。

该集合估计最多 2,000 token，其中全局经验最多可用 512。经验整条纳入，从不截断，因此相关的已存经验仍可能因排序或空间不足而落选。

用一个新的相关请求再看一次挑选结果：

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## 验证是否生效

在第二个会话中查看未过滤的记录，并再触发一个相关请求：

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

如果行号不是 1，请使用实际的未过滤行号。带来源的已存规则说明存储有效。保留 `customer_label` 的回答与召回一致，但不能证明召回：模型可能无需帮助也得出同样答案。Besydr 因空间或相关性不足而漏掉的经验，即使存储成功，也算召回检查失败。

## 变体

- 对用户级全局偏好，请明确说明它适用于所有项目。提取器对范围的判断很保守；请检查 `scope`，不要假定规则已变为全局。
- 实际工作请使用现有的开发角色。`developer` 智能体用 `developer` 作为经验文件夹；从 `memory_demo` 切换过去不会把本练习的限定范围经验带进该文件夹。
- 在较长会话中，Octomind 自行压缩时也可能启动提取。Besydr 在压缩成功后提取；没有任何设置能强制每个对话都生成经验。

## 故障排查

**/done 之后没有出现经验。** 保持进程打开，等待提取后再次列出。确认 `besydr` 插件条目未被禁用、Besydr 配置中 `[learning] enabled` 为 true，且对话中包含明确可复用的用户规则。提取器和核验器可能正当地拒绝候选项；不存在保证“保存这句话”的操作。

**经验存在但下个会话忽略它。** 检查项目键（包含 `.git` 的文件夹）和角色基名。召回受相关性和空间限制；项目事实作为待核实的假设召回，而非已确立的事实。

**显示的行不是过滤匹配到的行。** 不带匹配模式运行 `/learning list`，查看目标行当前的行号。后台更新可能改变顺序。`show` 和 `delete` 使用当前未过滤的热列表。

**热列表中缺少较旧的记录。** 淘汰机制可能把它们移到该范围的 `.archive/` 目录下。冷记录保留在磁盘上，并通过有界的词法检索纳入考虑。显式的 `/learning clear` 命令会删除当前角色/项目的热记录和冷记录；全局记录不受影响。

## 另请参阅

- [跨会话学习](../usage/13-learning.zh-cn.md)
- [Besydr 插件](../usage/14-supervisor.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [配置](../usage/03-configuration.zh-cn.md)
