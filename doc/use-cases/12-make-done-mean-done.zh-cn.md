# 接受“完成”之前先检查结果

设置完成度审查和可执行的检查，这样在你接受智能体的结果之前，“完成”就已经意味着你要求的改动真的能用。

## 问题

你让智能体修一个 bug，收到完成消息，自己跑测试才发现 bug 还在。任务越长，问题就越棘手：智能体可能忘掉某些需求，或者在很长的日志里漏看失败信息。
你需要与你的请求挂钩的完成度审查，以及一个检查实际文件的测试运行器。

## 你将搭建什么

- Besydr 插件提供的完成度检查、计划管理器，以及对超大纯文本工具结果的精简。新配置默认列出该插件；见[Besydr 插件](../usage/14-supervisor.zh-cn.md)和
  [Besydr 的工作机制](https://besydr.com/docs/mechanics)。
- 一个运行测试套件的[回合后护栏验证器](../usage/18-guardrails.zh-cn.md)。
- 一个带显式配置的 [MCP 服务器](../usage/07-mcp-tools.zh-cn.md)的[本地角色](../usage/06-roles.zh-cn.md)。

## 前置条件

使用 macOS 或 Linux、Unix shell，以及 Python 3.11 或更新版本。检查已安装的二进制、登录状态和 Python：

```bash
octomind --version
octomind login
python3 --version
```

按 Octofs [自己的安装说明](https://github.com/muvon/octofs#installation)安装它。它提供这里用到的 `shell` 和
`view` 工具。检查可执行文件，并把发现的路径保存在环境变量里；MCP 配置用 `{{ENV:TUTORIAL_OCTOFS}}`
读取这个由用户提供的值。

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## 步骤

### 1. 创建一个会失败的项目

该应用应当用一个空格连接名和姓。初始实现漏掉了这个空格。测试套件同时包含全名和单名两种情况。
你将授权智能体修改应用，同时保留这些断言。

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. 确认 Besydr 已连接

Octomind 不再内置监督器：完成度检查、计划管理器和精简都由 Besydr 插件完成。新配置默认列出它，所以这里无需开启任何东西。
生成一份单独的配置（保留常规登录），确认其中列出了该插件：

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

`besydr` 条目不能是 `enabled = false`。未安装 `besydr` 程序时，Octomind 会在首次使用时下载。
Besydr 读取 `octomind login` 保存的 Octomind hub 密钥，所以你不用设置密钥。

在 Besydr 自己的配置文件中，完成度检查（`[gate]`）、计划管理器（`[plan]`）和精简（`[condense]`）默认开启；
见 [Besydr 的配置](https://besydr.com/docs/configuration)。Besydr 默认还保留会话中的经验；
如果不想让本练习进入经验库，在那里设置 `[learning] enabled = false`。

保存 `.octomind-config/90-completion.toml`。下面的完整表会与生成的默认值合并。
该角色只显式使用已安装的 Octofs 服务器；不需要开发 tap 或额外安装服务器。

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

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

### 3. 添加独立的回合后测试运行器

验证器消费它的 JSON 载荷，运行真实的测试套件，并保存退出码和输出。失败时返回非空 stdout 并以非零状态退出，
让 Octomind 能排入一条 `<validation>` 消息。无条件运行的验证器可以避免把“尝试过的 shell 调用”误当成“测试成功运行”。

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

保存 `.agents/guardrails.toml`。这个验证器独立于 `[skills].auto_validation`，对确切的 `completion`
角色在每个 assistant 回合之后运行。

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. 证明验证器能抓到初始 bug

用一个空 JSON 对象直接调用该可执行文件；这个脚本不需要任何载荷字段。它应打印失败反馈并返回状态 1。
保存的 JSON 中应有非零的 `exit_code`。

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. 给智能体一份可观察的完成约定

启动配置好的角色，然后查看工具列表。Besydr 的完成度检查把符合条件的完成声明与你的请求和记录到的证据作比对。
它可能带着缺口清单让智能体返工，也可能把回合标记为未验证。它不保证模型写的每一句“完成”都意味着测试通过。

```bash
octomind run completion
```

把下面三行文字作为一个请求发送。shell 工具可以编辑该文件，不需要编辑工具。回复后用 `/plan` 查看 Besydr
维护的计划，用 `/info` 查看 Besydr 的记录行。小修复完全可能没有计划。`/plan` 只显示计划，不创建计划。

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. 接受完成之前查看保存的检查结果

等回合结束。护栏验证器在最后一条 assistant 消息之后运行，为后续请求排入失败反馈；它不会同步地把完成度检查的结论变成测试套件的结论。
如果保存的结果失败，就明确要求智能体处理它。

完成度检查的水平取决于它的模型，也不是代码审查。你明确的测试要求和验证器，为本练习建立了更强的运行时要求。

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. 试试更大的诊断结果

创建一个日志，里面是重复的状态行和一个失败标记。这个测试数据远超 Besydr 默认的精简阈值（估算 5,000 token），
但低于默认的工具结果硬上限。

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

要求完整输出，让 Besydr 有可精简的候选内容。精简需要智能体能读文件（本角色有 `view`）：Besydr 先保存完整原文，
并在缩短后的结果中写出它的路径。需要的行会逐字保留。它也可能全部保留；成为候选并不保证输出会缩短。

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## 验证是否生效

自己运行测试套件，并查看验证器的独立结果。应看到两个测试都通过，保存的 `exit_code` 等于 `0`。
诊断请求的正确答案应指出 `worker-17`。

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 变体

- 对有依赖关系的工作，要求实现、兼容性更新和验证分别带有独立的验收条件。计划是否有用由 Besydr 决定；
  在请求之间用 `/plan` 查看。
- 在 Besydr 的配置文件中修改 `condense.tokens_threshold` 或 `condense.adaptive`，然后重启 Besydr 的服务器使其读取文件。
- 在 CI 中，把修复提示词通过管道传给 `octomind run completion --format plain`，下一个 CI 步骤再运行
  `python3 -m unittest -v`。用测试进程的退出码作为验收信号。

## 故障排查

**智能体说做完了，但验证失败**。阅读 `validation.json`，把其中的失败作为下一个请求发回去。完成度检查的重试有上限
（每回合最多检查 3 次），回合后反馈不会撤回已显示的答案。保留独立的测试。

**没有出现计划**。只有在少数情况下才会生成计划，而且计划由 Besydr 管理。两个测试的修复可以不需要计划。查看 `/info` 中 Besydr 的记录行
和其配置中的 `[plan] enabled`，不要自己臆造创建计划的斜杠命令。

**什么都没精简**。检查 Besydr 配置中的 `condense.tokens_threshold`（默认 `5000`）、实际结果大小以及 `view`
是否可用。只有符合条件的纯文本结果会被缩减。精简器调用失败或决定保留整个结果时，结果保持原样。

**验证器从不运行**。核对角色名、项目工作目录和可执行位。用 `/loglevel debug` 查看启动错误。护栏解析失败会丢弃自定义规则；
主配置校验通过并不代表 `.agents/guardrails.toml` 有效。

## 另请参阅

- [Besydr 插件](../usage/14-supervisor.zh-cn.md)
- [Besydr 的工作机制](https://besydr.com/docs/mechanics)
- [护栏](../usage/18-guardrails.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
