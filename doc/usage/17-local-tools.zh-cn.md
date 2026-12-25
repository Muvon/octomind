# 本地工具：把项目脚本变成 MCP 工具

用本地工具把项目脚本暴露为 MCP 动作，无需添加 MCP 服务器配置。涵盖脚本头、输入和输出，以及发现和失败处理。

## 快速上手

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

在会话中，模型现在能在服务器 `local` 下看到 `echo`。运行 `/mcp list`（或 `/mcp full` 查看参数 schema）确认它已被发现：

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

`echo` 工具的参数是：

```json
{"message":"hello","uppercase":true}
```

成功结果是 `HELLO`。不经模型直接检查脚本：

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## 文件约定

| 方面 | 规则 |
|---|---|
| **路径** | `<workdir>/.agents/tools/<tool-name>`（无扩展名） |
| **工具名** | 文件名。须匹配 `[A-Za-z0-9_-]+`。文件名以 `-` 开头或含其他字符（如扩展名里的 `.`）时，Octomind 会跳过该文件。 |
| **可执行** | Unix 上须 `chmod +x`；不可执行文件被跳过（记调试日志）。非 Unix 平台（如 Windows）不检查可执行位——任何现存文件都视为可运行，能否运行由操作系统决定。 |
| **Shebang** | 第 1 行可以是 `#!...` shebang。头解析时跳过。Unix 文本脚本用解释器 shebang；Windows 直接启动不提供 Bash/shebang 适配。 |
| **头** | 开头的注释块。识别注释前缀 `#`、`//`、`--`。解析在遇到代码、注释开始后的第一个空行或 80 行后停止。 |

使用带受支持注释前缀且已安装解释器的语言。下面示例用 Bash、Python 和 Node；直接执行脚本取决于平台。

## 头 schema

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### 标签

| 标签 | 必需 | 说明 |
|---|---|---|
| `@description`（或 `@desc`） | 是 | 自由文本。续行（无前导 `@`）追加其后。 |
| `@param NAME TYPE DESC`（或 `@arg`） | 可重复 | 声明参数，见下。续行（无前导 `@`）追加到其描述。 |

未知标签记调试日志后忽略，使格式可扩展而不破坏现有工具。

### 参数语法

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **必填** — 名称前加 `*`（如 `*target`）。与 octomind 在 `/mcp full` 中呈现必填参数的方式一致。`*` 须紧贴名称：`*target`，而非 `* target`。
- **可选** — 无前缀。默认如此。
- **TYPE** — `string`、`number`、`integer`、`boolean`、`array`、`object` 之一。常见别名（`str`→string、`int`→integer、`num`/`float`→number、`bool`→boolean、`list`→array、`obj`/`map`→object）会归一化为对应的标准类型。省略或未知类型回退到 `string`。
- **DESCRIPTION** — 类型之后的全部内容，以单个空格连接。显示在工具参数文档中。

不带名称的裸 `*`（如 `@param * string ...`）或空的 `@param` 行被静默跳过（记调试日志）。若参数似乎消失，检查名称格式。

含各种写法的示例：

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### schema 生成

头被转换为标准 JSON-Schema 工具定义：

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

schema 告诉模型发送哪些值。本地执行器在启动脚本前不校验必填字段或类型：请在脚本内校验输入。可选参数没有生成默认值；在此头格式中数组没有项 schema，对象没有嵌套 schema。

## 调用约定

模型调用工具时，octomind 启动脚本，并提供：

| 通道 | 内容 |
|---|---|
| **stdin** | 全部参数的 JSON 对象（`{"message":"hi","uppercase":true}`）。一次写入后 EOF。 |
| **env `OCTOMIND_PARAM_<UPPER>`** | 每个参数一个环境变量。字符串/数字/布尔为自然字符串形式；数组/对象 JSON 序列化；`null` 变空字符串。只赋给出现的键。 |
| **env `OCTOMIND_TOOL_NAME`** | 工具名，供一个二进制处理多个时用。 |
| **env `OCTOMIND_WORKDIR`** | 会话工作目录（也是 `cwd`）。 |
| **stdout** | 给模型看的结果内容。 |
| **stderr** | 非空白 stderr 以 `[stderr]` 标记追加到结果——即使成功（退出 0）。stderr 只放你想让模型看到的内容；不要在那里泄漏进度闲话。 |
| **退出码** | 非零 → 工具错误。消息为 `local tool '<name>' exited with status <status>`，其后（非空时）是 `[stderr]` 块，再是单独的 `[stdout]` 块。 |

按语言选合适的输入方式。Bash 脚本通常读环境变量；Python 脚本常解析 stdin JSON。每次调用都带 JSON 载荷和所提供的参数变量。子进程还继承父环境，因此避免全局导出 `OCTOMIND_PARAM_*`。不提供位置参数。

### Bash 示例（环境变量驱动）

像快速上手那样存为 `.agents/tools/greet` 并设为可执行。

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Python 示例（stdin JSON）

存为 `.agents/tools/sum-values`：

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

例如保存后：

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

结果是 `6`。

### Node 示例

存为 `.agents/tools/capitalize` 并设为可执行：

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## 发现与生命周期

- **何时**：每当 Octomind 重建可用函数列表时，以及路由/执行本地工具时再次进行。发现就是 `read_dir` 加头解析；没有缓存。
- **何处**：**会话当前工作目录**：即你启动 Octomind 的目录，或你的 ACP 或 WebSocket 客户端设置的目录。
- **始终启用**：自动添加到每个角色的工具列表。无需添加 `[[mcp.servers]]` 条目，也没有 `allowed_tools` 过滤。例外：只读会话、用 `tap create` 创建的角色，以及没有 MCP 服务器的角色，不会得到本地工具。
- **重名**：本地工具与角色某服务器的工具同名时，会话启动以 `Duplicate tool names` 失败并指出两个来源；请改脚本名。若名称与会话中添加的工具匹配，以添加的工具为准。你无法靠把脚本命名为 `shell` 意外劫持 `shell`。
- **热重载**：编辑保存即可——执行时重新读脚本；下次函数列表重建时公布更新的 schema。无需重启会话。

## 错误与边界情况

| 症状 | 原因 | 解决 |
|---|---|---|
| 工具未出现在 `/mcp` 的服务器 `local` 下 | 不可执行（Unix） | `chmod +x .agents/tools/<name>` |
| 工具未出现在 `/mcp` 的服务器 `local` 下 | 头缺少 `@description` | 加上该行；调试日志显示 `parse … failed: missing @description` |
| 工具未出现在 `/mcp` 的服务器 `local` 下 | 文件名含 `.`（如 `mytool.sh`）或以 `-`/`.` 开头 | 去掉扩展名和前导标点——`mytool` |
| 输出含替换字符 | 二进制/非 UTF-8 stdout 有损解码 | 返回 UTF-8 文本；JSON 可选 |
| 工具超时 | 发送输入并等待输出的 300 秒上限；本地工具不可配置 | 让脚本更快或拆成多次调用 |
| 参数值看起来不对 | 脚本未校验就假定存在/类型 | 标记必填 schema 字段并在脚本中校验输入 |

300 秒的计时覆盖写入 stdin 和等待输出，不包括启动重试。当调用结束、超时或被取消时，Octomind 会杀掉脚本及其启动的进程。请让脚本的运行时间保持有限；如果要接收大型 JSON 载荷，请从 stdin 读取。

要查看发现时特定文件为何被跳过，用配置 `log_level = "debug"`、会话命令 `/loglevel debug` 或 tracing 配置提高日志级别。`--log-level` 属于 `octomind config` 并会持久化设置。

```text
/loglevel debug
/mcp full
/loglevel info
```

要为以后启动持久化调试日志：

```bash
octomind config --log-level debug
```

## 安全说明

本地工具是**磁盘上的任意代码**，以与 octomind 相同的权限运行。它们是给项目作者写好并提交到仓库的脚本用的。像对待 `package.json` 的 `scripts:` 或 `Makefile` 一样对待 `.agents/tools/`：信任来源。

检出带本地工具的第三方项目时，先审计再让模型调用。发现只公布 schema；被选中的工具脚本随后以 Octomind 进程权限运行。

## 对比

| 需求 | 用什么 |
|---|---|
| 向上下文注入领域*指令* | [技能](15-skills.zh-cn.md) |
| 一次性项目专属*动作*（发布、lint、拉取内部数据） | **本地工具** |
| 带 schema、提示词、多步逻辑的跨项目可复用工具 | 编写带 MCP 服务器的 tap |
| 需要常驻进程的工具 | 在 `[[mcp.servers]]` 配置外部 `stdio`/`http` MCP 服务器 |

## 源码参考

| 内容 | 来源 |
|---------|--------|
| 头、schema、发现、执行 | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| 注册与路由 | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs)、[src/mcp/mod.rs](../../src/mcp/mod.rs) |
| 检查与日志命令 | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs)、[src/commands/config.rs](../../src/commands/config.rs) |

## 另请参阅

- [技能](15-skills.zh-cn.md)
- [MCP 工具](07-mcp-tools.zh-cn.md)
- [护栏](18-guardrails.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
