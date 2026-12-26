# 应用项目约定，无需每次会话重复

把你的项目约定打包成常驻指令、可以重复使用的技能和可执行的检查，让这些约定在每一个相关的会话中都能生效。

## 问题

你一次又一次地纠正同样的问题：辅助函数的命名风格不对，领域代码导入了传输库，智能体把一个看似合理的实现当成已经完成。
在每次提示词里重复这些规则既费时间，又仍然会有遗漏。你需要的是常驻的项目指令、一个在处理相关工作时激活的技能，以及一项可执行的检查。

## 你将搭建什么

- 会话启动时加载的[项目 `AGENTS.md` 指令](../usage/03-configuration.zh-cn.md)。
- 一个[归属于某个命名空间、带内容激活规则的技能](../usage/15-skills.zh-cn.md)。
- 一个[本地 tap](../integration/04-tap-system.zh-cn.md)（由 Octomind 加载的、存放智能体和技能的文件夹），其中包含该技能和它的验证器（一个检查结果的脚本）。
- [用 `/skill` 查看和开关技能](../reference/02-session-commands.zh-cn.md)。
- 一个显式配置的 [MCP 服务器](../usage/07-mcp-tools.zh-cn.md)，用于读取文件和运行命令。

## 前置条件

你需要 macOS 或 Linux、一个 Unix shell，以及 Python 3.11 或更新版本：

```bash
octomind --version
octomind login
python3 --version
```

按照 Octofs 的[安装说明](https://github.com/muvon/octofs#installation)安装它。然后检查可执行文件，并把查到的路径导出，作为
`{{ENV:TUTORIAL_OCTOFS}}` 这个配置值：

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

不需要任何远程技能包。本地 tap 和它的技能会在下面由你自己编写。

## 步骤

### 1. 创建项目及其常驻指令

示例项目里有一个生成客户标签的函数，它错误地保留了首尾空白。项目的边界很简单：`domain.py` 只包含纯函数，名称使用 snake_case。

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 为约定编写可执行的定义

这项检查会查看每一个函数名和参数名，拒绝领域模块中的任何 import，并检查客户标签的行为。它检查的是最终的文件，
所以只凭一段写得漂亮的回答是无法通过的。

第一次运行必然失败，因为 `customer_label("  Ada  ")` 返回的结果带有首尾空白。

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. 编写技能及其激活规则

把下面的内容原样保存为 `project-tap/agents/conventions/skills/customer-domain/SKILL.md`。
目录名必须和 frontmatter 中的名称一致，`name` 和 `description` 都是必填项。

技能所在的路径把它绑定到 `conventions` 命名空间，这个名称与你即将创建的本地角色名一致。tap 技能中不要写 `domains:`。
写在同一规则行上的两项检查必须同时满足：`domain.py` 必须存在，并且新的用户请求中必须包含单词 `customer`。
分行书写的规则之间则是“或”关系。

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

确认你已经在会被发现的路径上保存了一个非空文件：

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. 在 tap 内添加技能验证器

用下面的命令保存脚本。技能验证器的第一个参数是 `assistant`，最终的 assistant 文本则通过 stdin 传给它。
这个验证器读取并消费该文本，然后检查实际的项目。

当它以非零状态退出，并向 stderr 打印错误（stderr 为空时则是 stdout）时，Octomind 把这段文本发回给智能体去修复。
退出 0 会把该技能的失败计数清零。`skill-validation.json` 显示运行的是哪项检查。

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. 启用自动激活和验证

保存 `.octomind-config/90-conventions.toml`。下面这个完整的 `[skills]` 表启用了这两种机制，脚本超时为 60 秒，
每个技能最多允许失败三次。激活超时字段是保留字段；这里展示的文件和内容规则是在进程内求值的。

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

把 `project-tap` 以名称 `tutorial/conventions` 注册为本地 tap。Octomind 目前只对 tap 中的技能运行验证器。
同一个脚本放在 `.agents/skills` 下是不会运行的。

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. 检查自动激活并完成修复

把请求作为一条消息发送。自动激活需要至少八个非空白字符，而这条规则需要单词 `customer`。
技能激活后，它的指令会添加到模型上下文。

收到回复后，`/skill` 应该显示 `customer-domain` 处于激活状态。请留意约定检查工具的输出，然后在“验证是否生效”一节中查看保存下来的验证结果。

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. 在新会话中检查手动激活

重新启动该角色。项目的 `AGENTS.md` 指令会独立于技能激活而加载。

```bash
octomind run conventions
```

在发送任务之前，先用确切的技能名把它打开，然后列出技能。手动激活不会对规则求值。在 `conventions` 会话中，使用不带前缀的名称即可激活带验证器的技能。
再次输入同样的开关命令就会把它关闭。单纯用 `/skill` 列出技能不会改变任何状态。

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## 验证是否生效

运行这项独立的检查，并查看技能验证器写下的记录。你应该看到 `CONVENTIONS PASS`，以及保存的 `exit_code` 为 `0`。
`/skill` 中的激活条目证明技能已经加载，JSON 文件则证明脚本确实运行过。

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 变体

- 对于只包含指令的技能，可以使用 `.agents/skills/customer-domain/SKILL.md` 并省略验证器。项目技能只要在 frontmatter 中写上
  `domains: conventions`，就支持自动激活；但自动查找验证器仍然需要 tap。
- 可以用 `OCTOMIND_SKILLS=customer-domain octomind run conventions` 预加载已注册的技能。这种方式会跳过激活规则，
  并按逗号分隔的确切技能名进行匹配。
- 把内容检查换成 `content(review)`，可以让技能在收到审查请求时激活；也可以再加一行规则作为另一个触发条件。tap 技能要放在角色的命名空间之下
  （即 `:` 之前的那个标签）。

## 故障排查

**技能出现在列表里但从不激活。** 请检查它所属的目录和规则，以及目录名与 frontmatter 中的名称是否一致。添加技能后需要重启。
自动激活会跳过非空白字符少于八个的消息，例如“ok”。

**验证器从不运行。** 请确认 `validate` 放在已注册的 tap 内，启用了 `auto_validation`，并且脚本有可执行权限。
`/loglevel debug` 会显示启动错误和超时错误，但这些错误本身不会产生修复反馈。

**智能体不再收到纠正意见。** 记录到三次失败之后，本例中的技能验证器就会停止重试。请修复根本问题，然后开启一个新会话。
如果脚本以非零状态退出，但没有捕获到任何输出，也不会产生反馈。

**加载的是另一份技能正文。** 按 frontmatter 中的名称匹配时，tap 的优先级高于项目和全局技能目录。请使用唯一的技能名，并让它与目录名保持一致。
`allowed-tools` 元数据并不会授予 MCP 权限。

## 另请参阅

- [配置与项目指令](../usage/03-configuration.zh-cn.md)
- [技能](../usage/15-skills.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
