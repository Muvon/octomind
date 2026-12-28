# 环境变量参考

用环境变量配置凭据、迁移状态目录，或诊断启动与脚本行为时使用本参考。它列出 Octomind 自己读取的变量（在 `src/` 中）、它的模型库读取的变量，以及仅用于构建和测试的变量。

## 开始使用

```bash
octomind login
octomind run
```

如果你使用自己管理的提供商密钥，请把它的实际值保存到环境变量或 `.env` 中，然后选择与之匹配的模型。`octomind config` 显示凭据是否存在及来源，但不显示密钥。

## .env 文件支持

Octomind 启动时自动加载 `.env` 文件，可代替在 shell 中导出变量。这对 API 密钥很有用：

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

Octomind 按优先级顺序加载两个位置的 `.env` 文件（后加载的优先）：

1. **用户级** — 共享配置目录中的 `<config_dir>/.env`（位于 `OCTOMIND_DATA_DIR` 或标准数据根目录下，与 `OCTOMIND_CONFIG_PATH` 无关）。所有项目共享。
2. **项目本地** — 当前工作目录中的 `./.env`。覆盖用户级文件。

系统环境变量是基础层，两个 `.env` 文件中的值会覆盖它们。

关键行为：

- **`.env` 覆盖系统环境变量**。当某个变量在两处都有定义时，以 `.env` 中的值为准。
- **项目本地 `.env` 覆盖用户级 `.env`**。工作目录中设置的键胜过共享配置目录中的同一键。
- **空值视为“未设置”**。值为空（或仅空白）的变量在 API 密钥来源检测中报告为 `NotFound`——但仍会覆盖之前的值。各提供商不一定把空字符串当作缺失。
- **来源跟踪。**`octomind config` 的凭据状态行显示每个变量来自系统环境（`System`）还是 `.env` 文件（`DotEnv`）。Octomind 比较加载 `.env` 前后的值，因此
  跟踪比较前后值，因此相同的 `.env` 值仍报告为原来的环境来源。

`YOUR_PROVIDER_KEY` 是你从该提供商获得的凭据。`.env` 解析发生在 CLI/配置加载之前；解析错误打印警告并停止其余 dotenv 步骤。
如果想让 `OCTOMIND_DATA_DIR` 选择用户级 `.env` 位置，请在启动环境中设置它。

## API 密钥

出于安全原因，所有 API 密钥从环境变量读取。**绝不要把 API 密钥放进配置文件**——`octomind
config --api-key provider:key` 命令在运行时被有意拒绝（“出于安全原因，API 密钥不能再写入配置文件”），并提示你改为导出对应环境变量。

提供商变量由 Octomind 使用的模型库 octolib 读取（版本 0.62.3，经 [providers.rs](../../src/providers.rs)）。下面的名称是各提供商的显式约定，不是通用的大写前缀规则。
密钥在提供商凭据检查和请求时读取；URL 覆盖在构建请求时读取，CLI 后端设置除外，它们在构建该后端时捕获。

### 提供商凭据

除非行内另有说明，均为必需；未设置的凭据不从其他提供商继承。

| 变量 | 模型前缀 | 读取时机 / 效果 |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | OpenRouter 凭据。 |
| `OPENAI_API_KEY` | `openai` | OpenAI 凭据；见下面的 OAuth 注意事项。 |
| `ANTHROPIC_API_KEY` | `anthropic` | Anthropic 凭据；见下面的 OAuth 注意事项。 |
| `DEEPSEEK_API_KEY` | `deepseek` | DeepSeek 凭据。 |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Google AI Studio 凭据。 |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | 非空的服务账号 JSON 路径，优先于标准 Google 变量。 |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | 兜底的服务账号 JSON 路径。Octomind 配置查看也会显示。 |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | 非空的 Bedrock bearer token；此适配器不使用 SigV4 访问密钥。 |
| `AWS_ACCESS_KEY_ID` | 仅查看 | 由 `octomind config` 状态行读取；设置它不能为当前 Bedrock 适配器认证。 |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Workers AI 令牌。 |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | 构造请求时必需的账户标识。 |
| `CEREBRAS_API_KEY` | `cerebras` | Cerebras 凭据。 |
| `GROQ_API_KEY` | `groq` | Groq 凭据。 |
| `TOGETHER_API_KEY` | `together` | Together 凭据。 |
| `FIREWORKS_API_KEY` | `fireworks` | Fireworks 凭据。 |
| `NVIDIA_API_KEY` | `nvidia` | NVIDIA 凭据。 |
| `MINIMAX_API_KEY` | `minimax` | MiniMax 凭据。 |
| `MOONSHOT_API_KEY` | `moonshot`、`kimi` | 规范前缀和别名共用的凭据。 |
| `XAI_API_KEY` | `xai` | xAI 凭据。 |
| `ZAI_API_KEY` | `zai` | Z.AI 凭据。 |
| `BYTEPLUS_API_KEY` | `byteplus` | BytePlus 凭据。 |
| `ALIBABA_API_KEY` | `alibaba` | Alibaba 凭据。 |
| `FEATHERLESS_API_KEY` | `featherless` | Featherless 凭据。 |
| `HETZNER_API_KEY` | `hetzner` | Hetzner 凭据。 |
| `OPENCODE_API_KEY` | `opencode-zen`、`opencode-go` | 两个 OpenCode 适配器共用的凭据。 |
| `INCEPTION_API_KEY` | `inception` | Inception Labs 凭据。 |
| `META_API_KEY` | `meta` | Meta Model API 凭据；缺失时回退到 `MODEL_API_KEY`。 |
| `TINKER_API_KEY` | `tinker` | Tinker 凭据。 |
| `WEBWRIGHT_API_KEY` | `webwright` | WebWright 凭据。 |
| `ISOQUANT_API_KEY` | `isoquant` | Isoquant 凭据。 |
| `REFLECTION_API_KEY` | `reflection` | Reflection 凭据。 |
| `XIAOMI_API_KEY` | `xiaomi` | Xiaomi MiMo 凭据。 |
| `OCTOHUB_API_KEY` | `octohub` | 网关凭据；`octomind login` 把它写入共享 `.env` 和当前进程。账户查询为旧版迁移也会读取它。 |
| `OLLAMA_API_KEY` | `ollama` | 可选；省略时为空凭据。 |
| `LOCAL_API_KEY` | `local` | 可选；省略时为空凭据。 |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### OAuth 变量

| 变量 | 读取时机 / 效果 |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | octolib 的 OpenAI OAuth 请求路径优先于 API 密钥认证。 |
| `OPENAI_OAUTH_ACCOUNT_ID` | 其请求路径要求与 OpenAI OAuth 令牌一起提供。 |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | octolib 的 Anthropic OAuth 请求路径优先于 API 密钥认证。 |

CLI 会话开始前，Octomind 会检查是否有 API 密钥；只要设置了任一 OAuth 访问令牌变量，这项检查就会失败。所以即使提供商支持 OAuth，仅有 OAuth 的配置也无法启动
`octomind run`。要使用 API 密钥，请从 `.env` 和启动环境中都删掉冲突的令牌：

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### 提供商路由与端点覆盖

除非行内写明“基础 URL”，每个 URL 变量替换适配器的默认请求 URL。不设置则使用内置端点。没有通用的 `GOOGLE_API_URL`，也没有通用的 `<PREFIX>_API_URL` 兜底。

| 变量 | 读取时机 / 效果 |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | 非空值覆盖默认 Vertex URL 中来自服务账号 JSON 的 `project_id`。 |
| `GOOGLE_VERTEX_LOCATION` | 默认 Vertex URL 的区域；未设置或为空白时默认为 `us-central1`。 |
| `AWS_BEDROCK_REGION` | 默认 Bedrock URL 的区域；未设置时默认为 `us-east-1`。 |
| `OPENROUTER_API_URL` | OpenRouter 请求端点。 |
| `OPENAI_API_URL` | OpenAI 请求端点。 |
| `ANTHROPIC_API_URL` | Anthropic 请求端点。 |
| `GOOGLE_VERTEX_API_URL` | 完整 Vertex 端点；绕过项目/区域的 URL 拼装。 |
| `GOOGLE_STUDIO_API_URL` | Google AI Studio 端点。 |
| `AWS_BEDROCK_API_URL` | Bedrock 端点，覆盖区域 URL 拼装。 |
| `CLOUDFLARE_API_URL` | 完整 Workers AI 端点覆盖；默认 URL 由 `CLOUDFLARE_ACCOUNT_ID` 构造。 |
| `CEREBRAS_API_URL` | Cerebras 端点。 |
| `GROQ_API_URL` | Groq 端点。 |
| `FIREWORKS_API_URL` | Fireworks 端点。 |
| `NVIDIA_API_URL` | NVIDIA 端点。 |
| `MINIMAX_API_URL` | MiniMax 端点。 |
| `ZAI_API_URL` | Z.AI 端点。 |
| `BYTEPLUS_API_URL` | BytePlus 端点。 |
| `ALIBABA_API_URL` | Alibaba 端点。 |
| `FEATHERLESS_API_URL` | Featherless 端点。 |
| `HETZNER_API_URL` | Hetzner 端点。 |
| `OPENCODE_ZEN_API_URL` | OpenCode Zen 端点。 |
| `OPENCODE_GO_API_URL` | OpenCode Go 端点。 |
| `XAI_API_URL` | xAI Responses 端点。 |
| `OCTOHUB_API_URL` | OctoHub 基础 URL。 |
| `OLLAMA_API_URL` | Ollama 的 OpenAI 兼容聊天端点。 |
| `LOCAL_API_URL` | 自托管 OpenAI 兼容聊天端点。 |
| `INCEPTION_API_URL` | Inception Labs 请求端点。 |
| `META_API_URL` | Meta Model API 请求端点。 |
| `TINKER_API_URL` | Tinker 请求端点。 |
| `WEBWRIGHT_API_URL` | WebWright 请求端点。 |
| `DEEPSEEK_API_URL` | DeepSeek 端点。 |
| `MOONSHOT_API_URL` | Moonshot 端点。 |
| `TOGETHER_API_URL` | Together 端点。 |
| `ISOQUANT_API_URL` | Isoquant 端点。 |
| `REFLECTION_API_URL` | Reflection 端点。 |
| `XIAOMI_API_URL` | Xiaomi MiMo 端点。 |
| `ALIBABA_WORKSPACE_ID` | Alibaba 工作空间；没有 `ALIBABA_API_URL` 且 `ALIBABA_API_MODE` 不是 `openai` 时，选择该工作空间的 Anthropic Messages 端点。 |
| `<PREFIX>_API_MODE` | `anthropic` 或 `openai`，即要使用的协议；其他值会被拒绝。为 `alibaba`、`deepseek`、`isoquant`、`local`、`minimax`、`moonshot`、`tinker`、`xiaomi` 和 `zai` 读取。 |
| `LOCAL_ANTHROPIC_MODELS` | 逗号分隔的 `local:` 模型 ID，它们始终使用 Anthropic Messages 协议。 |

如果要使用你正在运行的本地服务，可以参照下面的命令（请把模型换成该服务提供的模型）：

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### CLI 元提供商后端变量

`cli:BACKEND/MODEL` 运行已安装的可执行文件。Octomind 不检查 `cli` 的凭据；外部程序自行管理认证。归一化后的后端名在变量名中转为大写。

| 变量 | 后端构建时的默认值 / 覆盖行为 |
|---|---|
| `CLI_<BACKEND>_COMMAND` | 可执行文件；通常为后端名（`cursor` 用 `cursor-agent`）。 |
| `CODEX_COMMAND` | `CLI_CODEX_COMMAND` 之后的旧版 Codex 可执行文件兜底；默认 `codex`。 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 空；额外参数按空白切分，不做 shell 引号解析。 |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`；通用后端的模型参数标志。 |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`；通用后端的提示词参数标志。 |
| `CLI_CODEX_REASONING_EFFORT`、`CODEX_REASONING_EFFORT` | 以排在前面的变量为准；`low`、`medium`、`high`；未设置/无效时为 `high`。 |
| `CLI_CODEX_SKIP_GIT_CHECK`、`CODEX_SKIP_GIT_CHECK` | 任一为真值即启用跳过；默认 false。真值：`1`、`true`、`yes`、`on`，不区分大小写。 |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Octomind 配置

| 变量 | 说明 |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | 覆盖保存 Octomind 持久状态（配置、会话、日志、缓存）的目录。本机运行时套接字和依赖自带的模型缓存另算。每次解析数据路径时读取。默认：`~/.local/share/octomind`（Linux/macOS）或 `%LOCALAPPDATA%\octomind`（Windows）。在 Windows 上重定向 `HOME` 无效，所以这是让 octomind 使用一次性状态目录的可移植方法。 |
| `OCTOMIND_CONFIG_PATH` | 启动时读取，决定主配置的加载/迁移/保存路径。值为主配置 TOML 的路径；其父目录成为多文件合并的配置目录（合并那里所有 `*.toml` 文件）。默认文件：`~/.local/share/octomind/config/config.toml`（Linux/macOS）或 `%LOCALAPPDATA%\octomind\config\config.toml`（Windows）。 |
| `OCTOMIND_SKILLS` | 会话开始时预加载的逗号分隔**确切技能名**。没有别名、glob 或语义查找；未知名称各自失败。 而工作流步骤或 WebSocket 绑定中指定的技能则会以 `Skill <name> not found` 失败。 |
| `OCTOMIND_CAPABILITIES` | 会话开始时强制启用的逗号分隔**确切已安装能力名**。没有提供方/工具别名或模糊匹配；域和必需环境门槛照常适用。 |
| `OCTOMIND_RUN_LEDGER` | 由 `octomind workflow` 为其步骤设置：本次运行的私有费用账本路径。子进程继承它，并记入每次模型响应的费用。无需自行设置。 |
| `OCTOMIND_RUN_STEP` | 与 `OCTOMIND_RUN_LEDGER` 一起设置：进程在为哪个工作流步骤工作，使运行可以按步骤报告费用。 |
| `OCTOMIND_SERVER_TOKEN` | 每个 WebSocket 握手必须以 `Authorization: Bearer <token>` 出示的共享密钥。只来自环境，因此从不出现在 `ps` 中；未设置则关闭认证。见 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。 |
| `OCTOMIND_API_URL` | 进行账户/设备登录或遥测调用时读取；默认 `https://api.octomind.run`。覆盖控制平面基础 URL，而不是模型路由。 |
| `OCTOMIND_PANEL_URL` | 构造登录链接时读取；用配置的面板 URL 替换 `/app` 之前的前缀。未设置或不含 `/app` 的 URL 保持不变。 |
| `OCTOMIND_MEDIA_ROOT` | 每次附件解析时读取；WebSocket 服务器在此目录中查找唯一一个名称以 `<id>.` 开头的附件文件。默认：`/home/octo/.octomind/media`。见 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。 |
| `OCTOMIND_SHARE_URL` | 分享/分析时读取；`/share`（上传端点）和 `/analyze`（查看器链接）使用的网页查看器基础 URL。默认 `https://octomind.run`。仅在指向自托管实例或本地开发服务器时覆盖。 |
| `OCTOMIND_TELEMETRY` | 遥测初始化时读取。设为 `0`/`false`/`off`/`no` 关闭本次运行的用量遥测，设为 `log` 把载荷打印到 stderr 而不发送，其他任意值则无视配置强制开启。未设置 = 遵从配置中的 `telemetry`（默认开启）。见[遥测](#遥测)。 |
| `DO_NOT_TRACK` | 跨工具的退出标准（[consoledonottrack.com](https://consoledonottrack.com)）。遥测初始化时读取。修剪后除空/`0`/`false`（`false` 不区分大小写）外的任何值都关闭遥测，且在 `OCTOMIND_TELEMETRY` 和配置**之前**生效。 |
| `RUST_LOG` | 追踪过滤器（标准 `tracing`/`env_logger` 语法，例如 `RUST_LOG=debug` 或 `RUST_LOG=octomind=debug`）。CLI 模式（含 `run --daemon`）日志初始化时，设置它会打开 stderr 追踪订阅器（未设置 = 只有彩色日志宏，不输出追踪）。ACP/WebSocket 模式下它覆盖由 `log_level` 推导的各模式调试日志文件过滤器。 |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

预加载时，从会话的 `/skill` 和能力发现中选择实际已安装名称。例如 `code-review` 和 `filesystem` 已安装且符合条件时：

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## 遥测

Octomind 上报用量，使 CLI 依据证据而非猜测来改进。除非你登录了 Octomind hub，否则上报是匿名的；登录后，上报会关联到你的账户。遥测**默认开启**——用 `DO_NOT_TRACK=1`、`OCTOMIND_TELEMETRY=0`
或配置中的 `telemetry = false` 关闭。退出是本地且即时的：不发请求告知，也不缓冲任何内容。

首次在 stderr 为终端的运行中打印一次三行提示：发送什么、如何关闭、如何查看载荷。配置目录中名为 `telemetry-notice` 的文件记录它已显示过。

要确切看到会发送什么，用 `OCTOMIND_TELEMETRY=log` 运行任意命令。JSON 载荷在退出时打印到 stderr，不发请求。
`DO_NOT_TRACK=1` 仍优先：设置它时什么都不记录也不打印。

**发送哪些内容** — 每次调用一条 `start` 行，会话或工作流结束时一条 `session` 行，命令失败或程序 panic 时一条 `error` 行：

- 子命令名和用到的长标志**名称**（从不含其值）
- CLI 版本、操作系统、架构、安装来源（brew/cargo/docker/source/binary）、发布变体（`full`、`tui`、`server`、`headless`）、是否在 WSL 中运行，以及配置开启了多少插件
- 运行是否交互、在 CI 中、已登录或首次运行
- 会话概况：智能体标签、提供商和模型 id、时长、回合数、工具调用数、token 数（输入、输出、缓存读、缓存写、推理、压缩节省）、成本、压缩次数、MCP 服务器数、恢复/沙箱/只读标志，以及你用 Ctrl+C 打断了几次
- 会话如何结束：`ok`、花费阈值结束时为 `stopped`，或带固定类别的 `error`（下面的提供商类别，或 `io`、`parse`、`other`）。只有管道运行和工作流记为 `error`：交互、ACP 或 WebSocket 会话在回合失败后仍存续，该失败计入提供商失败
- 等待模型的时间、运行工具的时间，以及你发起回合的数量和总时间
- 会话启动了多少子智能体运行
- 会话内以下事件的**计数**，名称固定：在本进程中托管或作为进程启动的子智能体、启动失败的 MCP 服务器、护栏拒绝的工具调用、输出到达模型的护栏钩子或验证器、失败的技能验证脚本、激活的技能或能力、因相同轮次上限结束的回合，以及重新请求过的空模型回复
- 按工具的调用**计数**、按工具的失败**计数**和按斜杠命令的**计数**。内置工具名原样发送；其他（MCP）工具归约为 `ext:github` 之类固定类别，因为 MCP 工具名来自你的配置
- 按固定类别的提供商失败**计数**（`rate_limit`、`overloaded`、`auth`、`context_length`、`server`、`timeout`、`network`）——只有计数，从不含提供商消息
- 对 `octomind workflow`：工作流声明的 `name`（文件内的标签，绝不是加载路径）、步骤数、总计和是否失败
- 对 panic：Octomind 自身源码中抛出位置，以源文件和行表示，如 `src/acp/hosted.rs:332`（依赖则如 `tokio-1.54.1/src/runtime/park.rs:7`），带子命令和启动以来时间。不发送 panic 消息
- 在你机器上生成、不绑定任何身份的随机本地安装 id。如果已登录，事件归属到你的账户。

**哪些内容从不发送** — 你的代码、提示词、模型回复、文件路径、工具参数、shell 命令、环境值、仓库名或远程地址，以及错误消息。失败只以固定短标识报告（`network`、`timeout`、`io`、`parse`、`panic`、`other`）；panic 附加上述源码位置。

确切的传输键为：

| 对象 | 键 |
|---|---|
| Batch | `v`、`machine_id`、`version`、`os`、`arch`、`install`、`events` |
| 事件标识 | `name`、`ts`、`command`、`flags`、`kind`、`agent`、`provider`、`model`、`outcome`、`error_kind`、`location` |
| 事件度量 | `duration_ms`、`turns`、`tool_calls`、`tokens_in`、`tokens_out`、`tokens_cached`、`tokens_reasoning`、`cost_micro`、`compressions`、`mcp_servers`、`api_ms`、`tool_ms`、`user_turns`、`turn_ms`、`tokens_cache_write`、`tokens_saved`、`agent_runs`、`plugins`、`cancels` |
| 事件计数 | `tools`、`tool_errors`、`commands`、`api_errors`、`counts` |
| 事件状态 | `build`、`wsl`、`readonly`、`resumed`、`sandbox`、`tty`、`ci`、`signed_in`、`first_run` |

`counts` 的键为 `agent_hosted`、`agent_process`、`mcp_start_failed`、`guardrail_block`、`hook_note`、
`validator_note`、`skill_validation_failed`、`skill`、`capability`、`stop_identical_rounds` 和 `empty_retry`。

空/默认的可选字段省略；成本是整数的微美元。

传输的一切都是 `src/telemetry.rs` 中结构体的具名字段；声明的智能体/模型/工作流标识是字符串。本地记账不属于该传输 schema。事件在内存中缓冲，退出时在 2 秒超时保护下发送一次——发送最多给退出增加该超时时长，失败只记调试日志。

panic 会在发送任何内容之前结束程序，因此其行写到数据目录中的 `telemetry-crashes.jsonl`，由下一次运行发送。那里最多保留最新的 10 条。关闭遥测的运行什么都不发，并删除该文件。

`complete` 和 `compact` 跳过遥测初始化。工具、命令和事件计数按会话保存，因此服务多个会话的进程（WebSocket 服务器、ACP 智能体、托管在另一会话进程中的智能体、`/new` 之后的交互运行）报告每个会话自己的计数和加载该会话以来的时间。WebSocket 服务器在客户端关闭会话或用命令结束它时记录会话行并立即发送。收到 Ctrl+C 或 SIGTERM 时，它为仍持有的每个会话记录一行、关闭 MCP 服务器并发送缓冲内容，然后以状态 0 退出；第二次 Ctrl+C 或 SIGTERM 立即以状态 130 结束。当时处于回合中的会话不报告，服务器在任何会话之外统计的内容（如启动时失败的 MCP 服务器）也不报告。Start 行还读取 `CI`（真值规则同 `DO_NOT_TRACK`）和 `GITHUB_ACTIONS`（任何存在的 Unicode 值，含空值）；它们设置 `ci` 字段，不改变会话运行。

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## 安装脚本

`install.sh` 在自动化/CI 环境中使用的变量。

| 变量 | 说明 |
|----------|-------------|
| `GITHUB_TOKEN` | 用于认证安装请求的 GitHub API 令牌 |
| `GH_TOKEN` | 备选令牌变量（GitHub CLI 惯例） |
| `OCTOMIND_INSTALL_DIR` | 覆盖安装目录（默认 `~/.local/bin/`） |
| `OCTOMIND_VERSION` | 安装指定版本而非最新版 |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

从源码检出中运行；需要时 `GITHUB_TOKEN`、`GH_TOKEN` 和 `OCTOMIND_VERSION` 由用户提供。这些是安装器输入，不是 Rust 运行时读取的。

## OpenRouter 专属

这些归属请求头控制 OpenRouter 如何识别和排名应用。

| 变量 | 默认值 | 说明 |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | 发给 OpenRouter 的应用标题 |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | 发给 OpenRouter 的 HTTP referer |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | 逗号分隔的 OpenRouter 应用类别（`X-OpenRouter-Categories`） |

通常你不需要自己设置：Octomind 启动时（在 `.env` 加载步骤中，即使没有 `.env` 文件也无条件运行）**仅当未定义时**自动设为所列默认值。要覆盖默认值，导出你自己的值。

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## 模板变量

角色提示词占位符和 `octomind vars` 记录在[配置参考](03-config-reference.zh-cn.md#模板变量)中；它们不是进程环境变量。

## Webhook 钩子环境变量

处理传入 webhook 时钩子脚本可用。

| 变量 | 说明 |
|----------|-------------|
| `HOOK_NAME` | 触发的钩子名 |
| `HOOK_METHOD` | HTTP 方法，总是 `POST`，因为其他方法在脚本运行前被拒绝 |
| `HOOK_PATH` | 请求路径 |
| `HOOK_QUERY` | 查询字符串 |
| `HOOK_CONTENT_TYPE` | Content-Type 头的值 |
| `HOOK_SESSION` | 钩子挂接的会话名 |
| `HOOK_HEADER_*` | 每个 HTTP 头，形式为 `HOOK_HEADER_<NAME>`（大写，连字符变下划线） |

对处理 webhook 的脚本，原始请求体是 stdin。下面这个可执行脚本体打印要注入的消息：

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

用 `[[hooks]].script` 配置其路径；可运行的设置见[配置参考](03-config-reference.zh-cn.md#hooks)。

## 本地工具与护栏脚本变量

这些是 Octomind 为子进程设置的约定，不是启动配置：

| 变量 | 供哪些脚本使用 |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | 项目本地工具名 |
| `OCTOMIND_PARAM_<NAME>` | 一个本地工具参数，参数名大写；复杂值是 JSON 字符串 |
| `OCTOMIND_WORKDIR` | 本地工具、管道、钩子、验证器和 monitor；当前会话工作目录 |
| `OCTOMIND_SCRIPT_DIR` | 护栏管道、钩子和验证器；原始脚本目录，因为 `$0` 是会话快照副本 |
| `OCTOMIND_ROLE` | 护栏管道和验证器；当前角色 |
| `PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` | 护栏 `[[pipe]]` 标识和按会话计数器 |
| `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS` | 护栏 `[[hook]]` 调用元数据；success 为 `1` 或 `0` |
| `OCTOMIND_VALIDATOR` | 护栏 `[[validator]]` 名 |
| `OCTOMIND_MONITOR_ID` | 内置 monitor 命令标识 |

在相应脚本中使用导出的元数据，例如本地工具：

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

MCP stdio 子进程继承进程环境；服务器显式的 `env` 条目覆盖继承值。见 [MCP 工具](../usage/07-mcp-tools.zh-cn.md)。

## 动态环境变量名

| 使用场景 | 读取时机 / 覆盖行为 |
|---|---|
| tap 的 `{{ENV:KEY}}` 占位符 | 智能体解析时读取指定变量；未设置的值可能交互询问、追加到启动目录 `./.env` 并存入进程；显式空值会被接受。 |
| 含 `{{ENV:KEY}}` 的 MCP stdio `command`、`args`、`env` 或 HTTP `headers` | 启动/连接前从父环境解析。缺失/为空的依赖会阻止能力激活。显式子条目覆盖继承值。 |
| 技能 `env(KEY)` / `env(KEY=value)` 规则谓词 | 规则匹配时，将指定变量与给定确切值比较，未给值时要求非空存在。 |
| 凭据来源查看 | `octomind config` 在加载 `.env` 之前记录所有 Unicode 环境变量，并读取状态显示所需的键；它不定义其他设置。 |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

连接前把 `PRIVATE_API_TOKEN` 设为你服务器的凭据；键名由本配置选定。

## 运行时与平台变量

| 变量 | 作用 |
|----------|--------|
| `XDG_RUNTIME_DIR` | Unix 上把会话套接字/PID 文件放在 `$XDG_RUNTIME_DIR/octomind` 下；否则使用按用户的系统临时目录。 |
| `KITTY_WINDOW_ID` | 表示支持 Kitty 图形协议用于内联显示图片。 |
| `TERM` | 含 `kitty` 的值也选用 Kitty 内联图片协议。 |
| `TERM_PROGRAM` | `ghostty`/`WezTerm` 选 Kitty 图形；`iTerm.app`/`Tabby`/`vscode` 选 iTerm2 图片协议。 |
| `SHELL` | 读取用于提示词中的系统信息；未设置时显示 `unknown`。它不决定 tap 依赖执行器。 |
| `ProgramFiles`、`ProgramFiles(x86)` | Windows 依赖脚本启动时先探测这些目录下的 `Git/bin/bash.exe`，再回退到 PATH 上的 `bash`。 |
| `HOME`、`LOCALAPPDATA` | 默认数据/主目录路径的目录库平台输入；`HOME` 在技能测试中也直接保存/恢复。 |
| `TMPDIR` | macOS/Unix 的平台临时目录输入；经 `std::env::temp_dir()` 影响运行时文件和提取快照。 |
| `PATH` | 子进程/依赖查找可执行文件；源码测试直接保存/恢复，CLI 提供商读取。 |
| `CODEX_API_KEY`、`OPENAI_API_KEY`、`GEMINI_API_KEY` | `codex` 和 `antigravity` 引擎的 API 密钥；没有时引擎使用它自己的登录。见[外部引擎](../integration/06-outside-engines.md)。 |
| `WSL_DISTRO_NAME` | 它存在时，把遥测记录标记为来自 WSL。 |

这些输入在解析目录、可执行文件、提示词或图片协议时读取，不是 TOML 覆盖项。`KITTY_WINDOW_ID` 存在优先于 `TERM`，`TERM` 优先于 `TERM_PROGRAM`。
`src/` 中没有读取 Octomind 的 `HF_HUB_CACHE` 或 `HF_HOME`；锁定版本的 octolib Hugging Face 加载器把 `HF_HOME` 设为其共享模型缓存。
不要依赖这些旧文档名称来移动 Octomind 的嵌入权重。模型下载与 `OCTOMIND_DATA_DIR/cache/embeddings` 下的向量缓存分开。

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

在 Unix 上这使用 `/tmp/octomind`，带私有目录所有权/权限检查。

## 仅构建与测试变量

这些出现在 `src/` 中，但不是生产 CLI 设置。设置它们不会运行基准或测试。

| 变量 | 读取时机 / 默认值 / 用途 |
|---|---|
| `CARGO_PKG_VERSION` | 编译期 `env!`；嵌入 CLI 版本、品牌信息、ACP/MCP 实现信息、账户客户端信息和遥测。由 Cargo 提供。 |
| `CARGO_MANIFEST_DIR` | 测试中编译期 `env!`；定位仓库测试数据。 |
| `OCTOMIND_ACP_TEST_FIXTURE` | 非空标记选择子进程 ACP 测试桩；通常不存在。 |
| `OCTOMIND_RESOLVER_PROBE` | 临时解析器测试标记；保存/恢复以验证依赖隔离。 |
| `GIT_DIR`、`GIT_WORK_TREE` | 插件测试中保存/恢复以隔离 Git 检查；不是 Octomind 配置覆盖。 |

测试环境守卫还会读取/保存/恢复任意由测试选定的名称，包括上述运行时/提供商变量。这些测试桩名称和值不增加生产配置项。

## 常见问题

- **为什么我导出的密钥没有生效**？两个 `.env` 文件都会覆盖导出的值。最后请检查项目里的 `.env` 文件，因为即使是空赋值也会盖掉先前的值。
- **为什么自定义配置路径不加载它的 `.env`**？用户 dotenv 加载总是使用数据根目录下的标准共享配置目录。`OCTOMIND_CONFIG_PATH` 只决定 TOML 加载/保存行为。
- **为什么配置显示 AWS 已设置，Bedrock 却说缺密钥**？状态行检查 `AWS_ACCESS_KEY_ID`；提供商要求 `AWS_BEARER_TOKEN_BEDROCK`。
- **为什么 OAuth 在第一个请求前就失败**？Octomind 在会话开始前需要 API 密钥；见 OAuth 注意事项。
- **为什么关闭遥测后仍留下本地文件**？退出遥测不会关闭会话日志、本地记账或压缩归档。

## 源码地图

直接读取：[env_source.rs](../../src/config/env_source.rs)、[loading.rs](../../src/config/loading.rs)、
[directories.rs](../../src/directories.rs)、[account.rs](../../src/account.rs)、[telemetry.rs](../../src/telemetry.rs)、
[client.rs](../../src/mcp/client.rs)、[skill_auto.rs](../../src/mcp/runtime/skill_auto.rs)（`OCTOMIND_SKILLS`）、
[skill.rs](../../src/mcp/runtime/skill.rs)（技能 `env(KEY)` 谓词）、
[capability.rs](../../src/mcp/runtime/capability.rs)。提供商委托/预检：
[providers.rs](../../src/providers.rs)、[setup.rs](../../src/session/chat/session/setup.rs)。提供商名称和变量已在锁定的
`octolib 0.62.3` 源码 `src/llm/factory.rs` 和 `src/llm/providers/*.rs`（含 `cli/mod.rs`）中核对。模型缓存行为在其
`src/embedding/provider/huggingface/mod.rs` 和 `src/storage.rs`。

## 另请参阅

- [CLI 参考](01-cli-reference.zh-cn.md)
- [会话命令](02-session-commands.zh-cn.md)
- [配置参考](03-config-reference.zh-cn.md)
- [提供商指南](../usage/04-providers.zh-cn.md)
