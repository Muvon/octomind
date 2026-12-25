# 为每个任务设置花费检查点

围绕每个任务设置请求级和会话级的花费检查点，让 Octomind 中每个智能体任务都有可见、可预期的成本。

## 问题

你启动一个小任务让智能体自己干，后来发现重试和工具后续调用花的钱比你预想的多。单看账户余额，看不出是哪个请求导致的增长。
你需要一个请求阈值、一个会话检查点，以及比较各个任务成本的方法。

## 你将搭建什么

- [花费阈值和配置查看](../reference/03-config-reference.zh-cn.md)。
- [按角色的模型配置档](../usage/06-roles.zh-cn.md)和[按 tap 的模型映射](../integration/04-tap-system.zh-cn.md)。
- 用于账户和会话记账的 [`/usage`、`/info` 和 `/report`](../reference/02-session-commands.zh-cn.md)。
- 在本示例中避免空闲 ping 的[缓存保活设置](../usage/08-compression.zh-cn.md)。
- 一个用于小型、可观察的工具后续检查点的[本地工具](../usage/17-local-tools.zh-cn.md)。

## 前置条件

使用带 Python 3.11 或更新版本的 Unix shell。示例使用 `octohub:auto` 和你现有的 Octomind 登录。
首次解析 tap 时需要 Git。逐项检查前置条件：

```bash
octomind --version
octomind login
python3 --version
git --version
```

已有登录时会提示你已经登录。不需要外部 MCP 服务器：演练中用到的唯一项目工具由你自己创建。

## 步骤

### 1. 为本练习创建单独的配置

整个步骤中保持这个终端打开。环境变量覆盖选用演示项目下生成的一套完整配置；它不会移动你保存的登录信息。
该目录中的配置文件会合并在一起。

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. 设置检查点和模型配置档

把整个代码块保存为 `.octomind-config/90-budget.toml`。根级键必须位于所有表头之前。
下面的美元数值是练习用的阈值，不是对某个任务实际成本的估计。

`plugins` 这一行把生成的 `besydr` 条目换成禁用的条目：该插件会发起自己的模型调用，会混进这次对比。
条目按 `name` 合并，以后者为准。

会话阈值在自上次检查点以来累计成本达到 $1 时询问是否继续。接受后检查点重置。请求阈值在当前用户请求开始后累计超过
$0.10 时，在某个受检边界停止后续执行。任一阈值设为 `0.0` 即禁用。

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. 添加带独立模型映射的 tap 智能体

保存 `spend-tap/agents/spend-brief/default.toml`。这是你自己编写的本地 tap，因此不假定任何未发布的远程智能体。
它的清单不含角色模型配置档：上面的 `[taps]` 映射选择它的模型名称，它继承主配置档的其他参数。而普通的 `budget`
角色有自己的 512 输出 token 配置档。

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

注册该 tap，然后校验。运行时的 `--model` 覆盖优先于角色选择；角色模型名优先于 tap 映射；tap 映射优先于主模型名。
两个示例在这里都使用已登录的网关。

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. 安装检查点探针

这个脚本没有外部依赖。它的文件名会成为合成 `local` 服务器下的工具名。第一次模型请求可以要求调用它；
处理其结果时，会在下一次模型调用之前到达花费检查。

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. 比较账户用量与单个请求

逐行单独发送，每行等回答完再发下一行。`/usage` 获取你 Octomind 账户的花费和配额；它不是按会话的合计，
也不汇总独立提供商账户的账单。`/info` 包含会话成本和 token。`/report` 读取会话日志，按请求归类成本和工具使用。

在报告中找那两个请求。具体美元金额取决于提供商的实际计费，不预期固定数值。保活已关闭，Besydr 插件也为这次隔离对比而关闭。

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. 观察较低的请求阈值

保存 `.octomind-config/99-probe.toml`。文件名排在后面，因此覆盖第 2 步的请求阈值。
这个很小的正阈值让第一轮产生费用的工具调用成为后续调用前停止的候选点。它不会让第一次模型调用免费，也不会事先给它封顶。

```toml
max_request_spending_threshold = 0.000000001
```

开一个新会话以加载新配置：

```bash
octomind config --validate
octomind run budget
```

如果第一次调用记录到正成本并调用了工具，查找 `REQUEST SPENDING THRESHOLD EXCEEDED` 和工具后续已取消的提示。
只有文字的回复或零成本记录不能证明该检查点触发过。检查工具 schema，再明确要求调用工具重试。

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. 恢复正常的请求阈值

用下面这份完整的根级覆盖文档替换 `.octomind-config/99-probe.toml`：

```toml
max_request_spending_threshold = 0.10
```

让 tap 智能体执行一个非交互任务。可选参数是智能体名称；消息通过 stdin 传入。

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## 验证是否生效

校验合并后的配置，然后查看保存的设置和启动摘要：

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

应看到配置有效，且 Python 输出中 `max_request_spending_threshold` 等于 `0.1`。
`config --show` 是节选摘要，不是完整的 TOML 转储：它不打印每一个预算或保活字段。
使用自定义配置路径时，它显示的路径仍可能是默认路径；继续使用上面导出的路径。
第 6 步的阈值提示是行为层面的检查，`/report` 则给出观察到的请求成本。

这些阈值使用检查点处已记录的成本。进行中的请求可能超出，单个最终回答也未必经过工具后续检查。它们不是按任务预付的额度预留。
插件的后台工作和独立的外部服务也不会并入一个共享的硬性上限。

## 变体

- 使用你自己的 OpenAI 凭据时，先用 `test -n "$OPENAI_API_KEY"` 检查，再把 `openai:gpt-5.6-sol` 用作角色模型名或
  `"spend-brief"` 映射。按[提供商配置](../usage/04-providers.zh-cn.md)操作；比较实测的报告。
- 对需要完成度检查的任务，去掉 `plugins` 覆盖以重新启用 Besydr 插件，并把它的模型调用计入花费对比。
  见[Besydr 插件](../usage/14-supervisor.zh-cn.md)。
- 只有在需要受支持提供商的缓存刷新时才启用 `cache_keepalive_enabled = true`；ping 预算由模型定价推导，会自行停止。
  没有保活策略的提供商会跳过。

## 故障排查

**账单超过了阈值**。检查依据的是已累计成本，而不是下一个请求的报价。降低阈值、缩小输出上限，并查看工具后续调用和独立服务。
不要把它当作提供商账单上限。

**tap 使用的模型与预期不同**。用 `/role` 和 `/info` 查看解析出的角色。清单中的角色模型配置档会覆盖 `[taps]`，
`--model` 会覆盖两者。tap 映射只接受模型名字符串。

**没有账户用量**。如果 `/usage` 提示未登录，再运行一次 `octomind login`。独立的提供商密钥可以在没有 Octomind
账户的情况下运行会话，但其账户账单不在这个命令范围内。

**保活没有发出 ping**。它需要符合条件的提供商、可用的对话快照，以及在有限截止点之前足够长的空闲时间。
启用它不保证缓存命中或节省；请比较实际的会话报告。

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [压缩与缓存保活](../usage/08-compression.zh-cn.md)
- [本地工具](../usage/17-local-tools.zh-cn.md)
- [提供商](../usage/04-providers.zh-cn.md)
