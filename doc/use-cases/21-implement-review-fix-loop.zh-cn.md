# 持续修复改动，直到通过审查

构建一个次数有限的循环：先实现改动，再交给独立的审查智能体检查，然后按意见修正，一直重复到改动通过审查为止。

## 问题

你让智能体实现一项改动，审查时发现漏了用例，只好把反馈复制到另一条提示词里。第二次修复又可能引入新缺陷。
你希望实现、独立审查和修正轮次沿明确的路线进行，并有确定的停止点。

## 你将搭建什么

- 带条件边和 `max_transitions` 的[图工作流](../usage/09-workflows.zh-cn.md)。
- 用于编辑和审查同一批文件的[独立角色](../usage/06-roles.zh-cn.md)。
- 由 Octofs 提供的[外部 MCP 工具](../usage/07-mcp-tools.zh-cn.md)。
- 用于查看每次结论的 [JSONL 输出](../usage/11-structured-output.zh-cn.md)。

## 前置条件

在 macOS 或 Linux 上使用 Bash。安装 Python 3 和
[按其安装指南安装 Octofs](https://github.com/Muvon/octofs#installation)。
文件系统和 shell 工具由 Octofs 提供；Octomind 并不把它们作为内置工具发布。

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

登录检查应报告 `already signed in`；否则完成浏览器流程。工作流使用 `octohub:auto`。在新目录中做这个练习：
实现和修复步骤会在那里写入一个 Python 模块。

## 步骤

### 1. 创建练习目录并找到 Octofs 可执行文件

服务器命令将使用一个必填环境变量。这样无需假定安装路径即可解析到你安装的可执行文件。后续命令请保持此终端打开：

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. 注册服务器和两个角色

在 macOS/Linux 上把这段完整配置保存为 `~/.local/share/octomind/config/tutorial-review-loop.toml`。
如果覆盖了数据或配置路径，保存在当前基础配置旁边。`mcp` 参数是
[Octofs 文档中的 stdio 入口](https://github.com/Muvon/octofs#quick-start)。

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. 保存行为检查

在 `review-loop-demo/` 中保存 `test_slug.py`。实现必须把 ASCII 字母转为小写，把每一段非 ASCII 字母数字字符替换为一个连字符，
并去掉首尾连字符。

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. 保存有界图

在 `review-loop-demo/` 中保存 `review-loop.toml`。每个叶节点使用全新会话。审查者每次访问都读当前工作区，
所以修复结果可见，不依赖之前的实现总结。

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. 校验路由并检查工具权限

从某一步出发的边（步骤之间的路由）按文件顺序测试。以第一个匹配者为准；最后的无条件边是必需的兜底。没有 `when.output` 时，
匹配检查刚完成的节点，这里是 `verdict`。

模板中的 `(?m)^PASS\s*$` 匹配回答任意位置的独立 `PASS` 行，包括更长的拒绝意见里。它区分大小写，也不理解结论的含义。
所以评估者提示词禁止在拒绝时出现 `PASS` 行。如果同时指定 `contains` 和 `matches`，任一测试都能选中该边；
并不要求两者同时满足。

确认计划显示图模式、入口 `implement`、条件出口，以及到 `fix` 的兜底：

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

检查当前生效的工具。对 `tutorial-fs`，审查者应只看到 `view`；然后退出检查会话：

```text
/mcp full
/exit
```

### 6. 运行实现与审查循环

计数器统计顶层节点的执行次数，包括重复访问。首次通过需要三次访问：`implement`、`reviews`、`verdict`。
每个修复轮次再加三次。并行审查者算一个图节点，但各自发起模型调用。次数用尽时以错误退出，这不是通过的审查。

在 `review-loop-demo/` 中运行，让每个子进程看到同样的文件。成本阈值在已完成工作后检查，不是进行中请求的严格上限：

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## 验证是否生效

运行独立检查。应看到四个测试通过和 `OK`；然后查看最后一个评估者回答。下面的精确 `PASS` 检查比工作流模板的多行正则更严格。

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## 变体

- **要求整段回答就是结论**。把边的模式换成 `\APASS\s*\z`，在 TOML 字面量字符串中写成
  `'\APASS\s*\z'`。Rust 正则的绝对锚点能防止嵌在其他文字中的 `PASS` 行匹配。
- **只允许一次修复**。把 `max_transitions` 设为 `6`：首次通过三个节点，一次修正三个节点。如果第六个节点仍路由到下一次修复，
  工作流失败。
- **使用你仓库的检查**。同时修改角色、请求和审查者提示词，包括允许的编辑范围和确切的测试命令。让审查者的文件访问与编辑者的工具分开。

## 故障排查

**服务器无法启动**。在启动工作流的终端重新导出 `TUTORIAL_OCTOFS_BIN`，并用
`test -x "$TUTORIAL_OCTOFS_BIN"` 检查。`{{ENV:TUTORIAL_OCTOFS_BIN}}` 占位符必须解析为非空的可执行文件路径。

**图达到上限**。阅读保存的结论，修复反复出现的问题后再重跑。提高上限只是允许更多工作，不代表有进展。
失败前写出的文件仍在目录中。

**图接受了包含 PASS 的拒绝意见**。使用整段匹配的正则变体，并检查完整结论。匹配是文本层面的，无法推断周围文字与匹配行相矛盾。

**智能体说测试通过了，但你的检查失败**。以本地测试命令为可观察结果。查看 `slug.py` 和工具输出；
不要把模型结论或工作流成功退出等同于执行过测试。

## 另请参阅

- [工作流](../usage/09-workflows.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
- [结构化输出](../usage/11-structured-output.zh-cn.md)
