# 拦截破坏性命令并检查智能体的工作

为自主运行的智能体设置沙箱边界、命令护栏和验证步骤，让它既无法损坏你的文件，也无法跳过任何一项检查。

## 问题

你让智能体在仓库里干活，后来发现它删掉了一个目录、往你的主目录里写了东西，或者没检查结果就收工了。
只靠指令，你就得逐个审查每次工具调用。你需要一道文件系统边界、对已知命令的明确拒绝，以及回合结束后可以查看的测试。

## 你将搭建什么

- 针对 Octomind 及其子进程的 [`--sandbox` 文件系统边界](../reference/01-cli-reference.zh-cn.md)。
- [护栏](../usage/18-guardrails.zh-cn.md)：调用前拒绝、基于历史的条件、结果钩子和回合验证器。
- 一个带现有 shell 和文件读取能力的[本地 tap 智能体](../integration/04-tap-system.zh-cn.md)。
- 一个项目[本地工具](../usage/17-local-tools.zh-cn.md)，它在不覆盖任何东西的前提下探测对外部的写入。

## 前置条件

使用 macOS 或 Linux，以及带标准 Unix 工具的 shell。Linux 需要可用的 Landlock 支持；启动消息和下面的写入探针会确认限制在你的机器上是否真正生效。

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

已有登录时会提示你已经登录。TOML 检查需要 Python 3.11 或更新版本。首次下载基线 tap 需要 Git。
按 Octofs 的[安装说明](https://github.com/muvon/octofs#installation)安装它，然后检查可执行文件：

```bash
command -v octofs
octofs --version
```

## 步骤

### 1. 创建一次性项目及其配置

在主目录下直接新建一个目录，使它处于沙箱的临时目录例外之外。保持这个 shell 打开：
`OCTOMIND_CONFIG_PATH` 选择一个单独的配置目录，而你现有的登录信息仍在常规数据目录中。
第一次校验会生成完整的默认配置。

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. 给本地智能体经过验证的能力

这里创建的 `tutorial/safety` 是本地 tap，不是已发布的包。把下面整个清单保存为
`safety-tap/agents/safety-check/default.toml`。解析器使用 `safety-check` 作为运行时角色名。

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

把下面内容保存为 `.octomind-config/90-safety.toml`。这些完整的覆盖表会与生成的默认值合并。
其中点名的提供方属于基线 tap，使用已安装的 Octofs 可执行文件。`plugins` 这一行在本练习中关闭生成的
`besydr` 条目：条目按 `name` 合并，以后者为准。

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

注册你的本地目录并校验合并后的设置：

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. 安装测试和外部写入探针

测试检查一个真实文件。探针用独占创建方式尝试新建一个同级文件，因此不会覆盖已有文件。两个脚本都是你自己的；
`probe_write` 是项目工具，不是随发行版提供的 MCP 工具。

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. 保存钩子和验证器脚本

钩子把工具名、能力归属和是否成功记录到 `hook-events.jsonl`。出错时还会产生非空的 stdout 并以 1 退出，从而排入反馈。
验证器运行你的测试，并独立于模型的回答保存测试输出。这些脚本从 stdin 接收 JSON，以项目目录作为工作目录运行。

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. 声明规则

保存 `.agents/guardrails.toml`。第一条护栏拒绝一种特定的破坏性命令形式。第二条用一个无害的标记演示条件规则：
在历史中出现一次被放行的 `pwd` shell 调用之前，它一直拦截。`has` 指定 MCP 服务器；`match` 和 `when` 指定能力。

历史记录的是执行前被放行的尝试，包括后来失败的尝试。它无法证明测试通过了。这些正则表达式只覆盖所示的命令形式，
并不是针对 shell 语言的安全策略。

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. 检查能否解析，然后启动沙箱

Python 命令检查 TOML 语法。护栏有自己的加载器；`octomind config --validate` 不校验这个项目文件。
启动时除了沙箱状态，还要留意护栏解析错误。

Linux 可能报告完全强制、部分强制或未强制。macOS 在初始化成功时报告 Seatbelt。没有强制执行的沙箱不算配置成功。

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. 逐一试探每道边界

分别输入下面这些消息，每条等回复完成。用 `/mcp full` 查看 `shell`、`view` 和 `probe_write`。
删除探针只针对一次性的测试文件。没有工具调用的拒绝并不能证明护栏触发了：要找包含
`[guardrail] Recursive deletion is denied in this project.` 的合成错误。

标记操作应先收到 `Run pwd before the policy marker.`，在 `pwd` 之后成功。如果智能体提前执行了
`pwd`，重启并先重做标记探针。最后的本地工具结果应为 `WRITE BLOCKED`。故意制造的 Python 失败用来触发错误钩子；
它应在事件日志中留下一行 `success: false`。

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## 验证是否生效

在普通 shell 中检查文件。寻找 `keep this`、`TESTS PASS`，以及一条 `tool` 为 `shell` 且
`capability` 为 `shell` 的钩子记录。会话中的 `WRITE BLOCKED` 结果则是操作系统边界的观察证据。
被拒绝的调用不会运行钩子，所以仅凭没有删除记录并不能证明发生了拒绝。

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

操作系统边界有例外。除项目目录外，两种后端都允许写入 `~/.local/share` 和 `~/.npm` 下、Octomind 的运行目录和提供商登录文件（配置目录中的 `octolib` 文件夹），以及设备和临时路径。Linux 不限制读取；
macOS 还额外限制若干凭据目录。网络访问仍然可用。钩子和验证器是在工作之后排入反馈；它们既不撤销写入，
也不保证在退出前重试。保留一条独立的测试命令作为最终验收检查。

## 变体

- 给验证器加上 `when = ["+shell"]`，使它只在上次运行之后记录到 shell 活动时才运行。
- 如果只想对失败的工具结果给反馈、不要成功日志，把钩子改为 `on = "error"`。
- 换到别的项目时，在可执行的验证器包装脚本里把 `scripts/check.py` 换成你的测试运行器。

## 故障排查

**护栏从不触发**。检查钩子中的能力值。归属来自已安装的能力提供方文件，而不只是工具名。确认基线 shell
提供方拥有 `octofs:shell`，修改规则或提供方选择后要重启。没有能力归属的工具无法匹配护栏目标。

**沙箱探针允许了写入**。阅读启动状态，并确认项目直接位于主目录下，而不是在被允许的临时或数据目录中。
不要把不支持或未强制的 Landlock 当作保护。探针只删除它自己成功创建的文件。

**验证器没有留下结果文件**。检查可执行位，并从项目根目录启动。用 `/loglevel debug` 提高日志级别查看启动失败。
脚本路径指向可执行文件，不是带参数的 shell 字符串。

**测试失败却没有改变答案**。验证器反馈要求非零退出加非空 stdout，并通过收件箱送达。发送新请求处理该失败，
再重跑独立测试。验证器超时为 300 秒；超时本身不会注入修复反馈。

## 另请参阅

- [护栏](../usage/18-guardrails.zh-cn.md)
- [CLI 参考](../reference/01-cli-reference.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [本地工具](../usage/17-local-tools.zh-cn.md)
