# 让智能体正确运行你的项目检查

把项目脚本暴露为带类型的本地工具，让 AI 编程智能体在你的仓库中都能运行正确的构建、测试和发布命令。

## 问题

你的团队已经有构建、测试和发布脚本，但新的智能体会话不知道它们的名称和参数。你一遍遍解释同样的命令，
智能体有时还换成通用的测试命令，漏掉项目里的检查。给脚本配上可发现的描述和带类型的参数，智能体就能直接调用它。

## 你将搭建什么

- 从工作目录的 `.agents/tools/` 中发现的[本地工具](../usage/17-local-tools.zh-cn.md)。
- 由脚本头部生成的[工具描述和参数 schema](../usage/17-local-tools.zh-cn.md)。
- 用 `/mcp list` 和 `/mcp full` [查看 MCP](../reference/02-session-commands.zh-cn.md)。
- 用[管道会话](../usage/05-sessions.zh-cn.md)在终端重复同一项检查。

## 前置条件

使用带 Bash 和常用命令行工具的 macOS 或 Linux。检查二进制文件和 shell：

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

登录 Octomind hub，即默认设置使用的模型服务。如果你尚未登录，此命令会启动浏览器登录；否则它会报告你已经登录：

```bash
octomind login
```

你将使用内置 tap 中默认的 `assistant` 智能体和你配置的模型。创建文件之前先检查配置：

```bash
octomind config --validate
```

应看到 `Configuration is valid.`。示例脚本不需要外部 MCP 服务器或包管理器。

## 步骤

### 1. 创建带真实检查脚本的小项目

在你存放实验项目的目录中用 Bash 运行这些命令。使用新目录，避免示例覆盖现有项目的脚本。检查会验证项目 README 存在且非空。

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. 把脚本包装成本地工具

把下面的包装脚本保存到 `octomind-tools-lab/.agents/tools/project_check`。文件名即工具名。使用字母、数字、下划线或连字符；
不要给工具文件名加 `.sh` 扩展名。

连续的注释块提供 schema。`*suite` 使该字符串参数为必填。`verbose` 是可选布尔值。脚本仍然要检查自己的输入；
schema 不能代替脚本的校验。

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. 让模型使用之前先检查包装脚本

Octomind 以会话工作目录作为当前目录运行包装脚本。参数同时以 stdin 上的 JSON 对象和
`OCTOMIND_PARAM_<UPPERCASE_NAME>` 环境变量两种形式传入。本脚本使用环境变量形式。

成功时 stdout 成为工具结果。非零退出产生错误结果；stderr 会带 `[stderr]` 标记一并包含。
这次直接用 shell 检查时，应看到两行：`Checked README.md from the project root`，然后是 `PASS: docs`。

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. 查看发现到的工具

从 `.agents/tools/` 所在的 `octomind-tools-lab` 启动会话。另一个工作目录中的脚本不会成为本会话的工具。

```bash
octomind run assistant
```

### 5. 阅读 schema 并调用检查

在 Octomind 提示符下逐条输入下面内容。`/mcp list` 应在 `local` 下列出 `project_check`。
`/mcp full` 应显示它的描述、必填字符串 `suite` 和可选布尔值 `verbose`。

最后一条是你给模型的请求。模型措辞可能不同；脚本成功的输出是 `PASS: docs`。
接受智能体的总结之前，先核对实际的工具活动。

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. 确认脚本失败会传到智能体

请求一个不支持的 suite。包装脚本会把它转给检查脚本，后者向 stderr 写出 `Unsupported suite: missing; choose
docs` 并以状态 2 退出。智能体应报告检查失败，而不是声称文档通过。

回复后输入 `/exit` 回到 shell。

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. 不开交互会话重复成功的调用

通过 stdin 传入提示词。`run` 的位置参数是角色，而不是消息。这次调用使用同一工作目录，发现同一个包装脚本。

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## 验证是否生效

在 `octomind-tools-lab` 中再开一个会话：

```bash
octomind run assistant
```

查看 schema 并请求调用：

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

应看到 `project_check`、它的两个参数，以及包含 `PASS: docs` 的成功工具结果。没有工具调用就声称成功的句子，
不能验证发现或执行。

## 变体

- **现有测试脚本**。把包装脚本中的 `exec bash scripts/check.sh` 调用换成团队文档中记录的脚本和支持的参数。
  参数值要加引号，并保留脚本的退出状态。
- **构建或部署脚本**。另建一个名称和描述不同的可执行包装脚本。如果部署脚本有文档化的 dry-run 模式，
  在启用真实部署之前先把该模式显式暴露出来。
- **结构化参数**。使用 `array` 或 `object` 头部类型，并在脚本中解析 stdin 的 JSON。复杂值在对应的环境变量中也是 JSON 字符串。
- **自动化**。在已有 Octomind 凭据和项目代码检出的任务中使用第 7 步的管道命令。当消费方需要结构化会话事件时，选用 `--format jsonl`。

## 故障排查

**`/mcp list` 中没有列出该工具**。检查会话工作目录、可执行位和文件名。头部需要非空的 `@description`。
所有头部标签要放在一起，位于头部开始后的第一个空行或可执行语句之前。只扫描前 80 行。默认的 `assistant`
智能体带有 MCP 服务器；没有 MCP 服务器的自定义角色不会得到本地工具。

**脚本拿到空参数**。用 `OCTOMIND_PARAM_SUITE`，不是 `SUITE`。可选参数可能缺失，应在包装脚本中给默认值。
即使头部把 `suite` 标为必填，也保留必填参数检查。

**包装脚本手动运行正常，但在会话中找不到项目文件**。相对路径以会话工作目录为基准解析，而不是 `.agents/tools/`。
在项目根目录启动 Octomind，或在包装脚本中使用提供的 `OCTOMIND_WORKDIR` 环境变量。

**长脚本超时**。本地工具执行超时为 300 秒。把操作拆成有界的检查，或用现有的任务系统处理更长的工作。
脚本头部的 `timeout` 注释并不能配置这个上限。

## 另请参阅

- [本地工具](../usage/17-local-tools.zh-cn.md)
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [会话](../usage/05-sessions.zh-cn.md)
