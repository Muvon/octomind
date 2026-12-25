# 动态 MCP 服务器：运行时添加 MCP 服务器

任务中途需要更多工具时，用内置 `mcp` 工具在实时会话中连接和管理 MCP 工具服务器。本指南面向想决定哪些连接保留到以后会话的用户。

## 开始使用

`mcp` 工具位于内置 MCP 服务器 `runtime` 中。你的角色须包含该服务器并允许 `runtime:mcp` 或 `runtime:*`。内置 tap 中，`octomind` 智能体带有它；默认的 `assistant` 智能体没有。

```bash
octomind run octomind
```

添加服务器前先让 AI 查看现有服务器：

```text
List your MCP servers and tell me which are enabled.
```

AI 用这个 JSON 参数对象调用 `mcp`。下面的 JSON 示例是工具参数，不是 shell 或斜杠命令。

```json
{
  "action": "list"
}
```

结果区分 `Configured servers:` 和 `Dynamic servers:`。配置行含服务器类型和 `active` 标签；动态行显示启用/停用状态。两者都含存储的工具过滤器和持久化标记。配置的 `active` 标签不是实时健康探测；用 `/mcp health` 诊断连接。实际清单取决于角色、tap 和配置。

## 连接服务器

`add` 注册服务器但不连接；`enable` 连接、发现其工具并暴露给 AI。动态注册属于当前会话。

### stdio 服务器（本地工具）

已安装 `octocode` 且在 Octomind 进程的 PATH 上时，让 AI：

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

对应的 `mcp` 调用是：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

这里用的是默认配置模板中的 Octocode 启动参数。不要假定固定的工具数量或集合：用 `enable` 返回的名称或查看 `/mcp list`。

`timeout_seconds` 可选，默认 **30**。对工具调用它是空闲截止时间，有 MCP 进度时重置。仅当服务器无法报告进度，也无法为有界的长时间工作返回任务时才调高。

### HTTP 服务器

对已在 `http://localhost:3000/mcp` 运行的 MCP 服务器，用这些参数。把 URL 换成服务器的实际 MCP 端点；普通 REST API URL 不够。

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

动态工具不接受 `headers`、`env` 或 `cwd`。服务器需要这些字段的自定义值时改在 TOML 中定义。例如放进配置目录的 `.toml` 文件并用匹配角色重启。启动 Octomind 前在环境中提供 `MY_MCP_TOKEN`。

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` 精确匹配完整角色名。静态服务器配置见[配置参考](../reference/03-config-reference.zh-cn.md)。

### 工具过滤

把所需过滤器传给 `enable`，使用服务器清单中的实际名称。例如服务器报告 `semantic_search` 时，这样只暴露该工具：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

末尾 `*` 匹配名称前缀；`tools: []` 暴露全部清单。每次 `enable` 都在已暴露的工具上追加，所以要缩小集合，请先 `disable` 该服务器：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

当前动态连接路径应用传给 `enable` 的过滤器。传给 `add` 的 `tools` 值存入服务器配置，但动态 `enable` 本身不应用它。另外，`enable` 过滤器不写回存储配置：`persist` 保存注册的配置，而非临时过滤器。要持久限制，首次注册时就带 `tools`，并把同样过滤器传给 `enable`。例如用这个 `add` 替换上面不受限的那个：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

持久化后在下一会话核对清单。

## 持久化或断开服务器

服务器好用就持久化：

```json
{
  "action": "persist",
  "name": "octocode"
}
```

这会在 Octomind 配置目录写入 `mcp-octocode.toml`。对从配置加载的服务器同样有效。

| 持久化时状态 | 保存的 `auto_bind` |
|---|---|
| 已启用且有当前角色 | 确切的当前角色名 |
| 已停用 | 清空；显式角色 `server_refs` 仍可选用该服务器 |

配置目录在 macOS/Linux 为 `~/.local/share/octomind/config`，Windows 为 `%LOCALAPPDATA%/octomind/config`。设置了 `OCTOMIND_DATA_DIR` 时为 `$OCTOMIND_DATA_DIR/config`。`persist` 总写到那里，即使 `OCTOMIND_CONFIG_PATH` 让启动加载别的目录。测试持久化请用常规数据目录：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

持久化的 `mcp-*.toml` 文件在常规配置文件之后加载并覆盖同名服务器。停用服务器只影响实时工具面，不改写保存的配置：

```json
{
  "action": "disable",
  "name": "octocode"
}
```

要停用服务器并移除保存的覆盖，分别调用：

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` 只删除 `mcp-octocode.toml`；不断开实时服务器，也不移除其他配置文件中的声明。`remove` 注销动态条目并清理其进程，但不删除保存的 TOML。

## 常见问题

**为什么不能输入 `/mcp add`？** 服务器由 `mcp` 工具管理。给人用的 `/mcp` 命令只做查看，仅支持 `info`（默认）、`list`、`full`、`health`、`dump` 和 `validate`：

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**为什么启用失败或没暴露工具？** stdio 检查可执行文件和参数，HTTP 检查真实 MCP 端点和认证。用 `/mcp health` 和 `/mcp full`，并把过滤字符串与返回的工具名对照。若缺少 `mcp` 本身，检查角色的 `server_refs` 和 `allowed_tools` 是否有 `runtime` 访问。tap 智能体需要 `runtime` 能力。

**为什么服务器下一会话又回来了？** `disable` 和 `remove` 不改保存的配置。用 `unpersist` 移除持久化覆盖，并检查其他声明或显式角色引用。

## MCP 管理参考

| 动作 | `action` 之外的参数 | 效果 |
|---|---|---|
| `list` | 无 | 显示配置和动态服务器及状态 |
| `add` | `name`、`server_type`；stdio 用 `command`，HTTP 用 `url` | 注册不连接；可选 `args`、`tools`、`timeout_seconds` |
| `enable` | `name`，可选 `tools` | 连接并按给定过滤器激活发现的工具 |
| `disable` | `name` | 停用工具但保留注册 |
| `remove` | `name` | 移除动态注册；不编辑配置文件 |
| `persist` | `name` | 保存注册配置，设置或清空 `auto_bind` |
| `unpersist` | `name` | 删除对应的 `mcp-<name>.toml` 覆盖 |

要在会话中创建智能体，使用 `action="create"` 的 `tap`；智能体设置和执行见[多智能体委派](05-multi-agent-delegation.zh-cn.md)。

实现：[运行时服务器管理](../../src/mcp/runtime/dynamic.rs)、[工具清单与过滤](../../src/mcp/server.rs)、[角色/服务器选择](../../src/config/mcp.rs)。

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [多智能体委派](05-multi-agent-delegation.zh-cn.md)
