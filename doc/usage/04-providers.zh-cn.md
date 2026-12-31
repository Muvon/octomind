# AI 提供商：多 LLM 模型路由与本地模型

用 `provider:model` 的写法选择模型并完成认证。本指南涵盖 Octomind hub、直连提供商、本地端点，以及由命令行工具支撑的模型。

## 从 OctoHub 开始

出厂配置默认使用 Octomind hub（`octohub:` 模型）。最短的设置方式是在终端里运行 `octomind`，在首次运行界面上选择 hub；也可以直接登录：

```bash
octomind login
octomind
```

`octomind login` 会启动设备授权流程，显示一个简短的验证码，并打开浏览器里的确认页面。确认之后，Octomind 把 `OCTOHUB_API_KEY` 保存到 `<data-dir>/config/.env`，把账户会话保存到 `<data-dir>/config/auth.json`。通过 hub 使用的模型不需要另外的凭据。

默认模型是 `octohub:auto`。如果想在某一个会话里改用 hub 提供的另一个模型，请显式传入模型覆盖参数：

```bash
octomind run -m 'octohub:<model>'
```

把 `<model>` 换成 hub 提供的模型名。Octomind 会发送任何非空的名称，你的密钥能否使用该模型由 hub 决定。

如果要使用另一套 OctoHub 网关部署，把 `OCTOHUB_API_URL` 设为它的基础地址，把 `OCTOHUB_API_KEY` 设为那套部署签发的凭据。例如，你的网关在本机 8080 端口上监听：

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### 用 `octohub:auto` 按用途路由

Octomind 在 `X-Model-Purpose` 请求头中说明每个请求的用途，让网关可以按用途为 `octohub:auto` 挑选模型。它只发送下面两个值之一：

| 用途 | Octomind 配置 |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

出厂配置让两者都使用 `octohub:auto`。下面是对现有配置段的修改，并不是一份完整的替换配置，请保留它们的其他字段：

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

这个请求头还保留了 `supervisor` 这个值，不过 Octomind 已经不再发送它：现在由 Besydr 插件做这项工作，用它自己的请求和设置。路由和模型是否可用都由网关控制，Octomind 并不实现网关的路由策略。

## 自带密钥

你也可以不使用 hub。最短的路径是交互式设置：

```bash
octomind configure
```

选择你的提供商，在提示时输入密钥（输入内容不会显示），再选择主模型。然后设置向导会询问压缩是否使用同一个模型；如果想给压缩挑一个更便宜的模型，就回答 `n`。密钥保存在用户级的 `<data-dir>/config/.env` 里（在 Unix 上只有所有者可以访问），永远不会写进 `config.toml`。当还没有任何配置时，第一次以交互方式启动 `octomind` 也会出现同样的界面。

负责检查智能体工作的程序 Besydr 使用自己的两个模型，默认是 `octohub:auto`，需要 hub。因此在已安装 Besydr 时，选好提供商后设置向导会问 `Set up Besydr's models now? [y/N]`；回答 `y` 会打开 `besydr configure`。

如果想手动设置，就导出你的凭据。以 OpenAI 为例：

```bash
export OPENAI_API_KEY="your_key"
```

把 `your_key` 换成你的凭据。在生成的配置里，修改两个现有配置段中的 `name`，其他设置保持不变。如果只覆盖主模型，出厂的压缩配置仍然会用 Octomind hub：

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

然后校验配置并启动会话：

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

请使用你的提供商账户能够访问的模型。角色里显式指定的模型会覆盖主默认值；如果出现的是别的模型，请查看[角色](06-roles.zh-cn.md)。

### 环境文件优先级

提供商客户端从环境中读取凭据。`octomind config --api-key` 会拒绝保存密钥；请把凭据放进环境变量或 `.env` 文件，或者让 `octomind configure` 替你写用户级的 `.env`。

Octomind 从三个来源加载凭据，后面的来源覆盖前面的：

1. 进程环境变量
2. 用户级的 `<data-dir>/config/.env`
3. 项目本地的 `./.env`

项目里的 `.env` 可以选用和用户文件不同的凭据。例如，在 `.env` 里写下面这一行（换成你的实际密钥），并且不要把这个文件提交到版本控制里：

```bash
OPENAI_API_KEY="your_key"
```

如果想让导出的环境变量生效，请删掉后加载文件里过时的赋值。各个提供商对空值的处理方式并不一样，所以不要指望用一个空赋值来回退到别的凭据。`OCTOMIND_CONFIG_PATH` 不会改变用户凭据目录。

## 本地端点地址

在 `octomind configure` 里，运行在这台电脑上的任何模型服务器都请选择 `local`。`ollama` 那一行指的是 Ollama Cloud。

`local:` 默认使用 `http://localhost:11434/v1/chat/completions`。`ollama:` 默认使用 `https://ollama.com/v1/chat/completions`，所以要使用本地的 Ollama 服务器，需要显式设置端点：

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

这要求该模型在你正在运行的服务器上可用。如果想让所有模型请求都留在本地，也要配置压缩模型；像 Besydr 这样的插件有它自己的模型设置。`LOCAL_API_URL` 和 `OLLAMA_API_URL` 要写完整的端点路径；`OCTOHUB_API_URL` 接受的是基础地址。`openai:` 适配器使用 Responses API；如果本地端点兼容的是 Chat Completions，请使用 `local:`。

## 由本地命令行工具支撑的模型

特殊的元提供商 `cli` 会执行一个本地的智能体命令行工具，并且跳过提供商凭据校验。它的格式是 `cli:<backend>/<model>`：

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

请选一个你安装的后端能接受的模型，并修改现有的 `[model]` 表。后端需要单独安装并完成认证。已知的适配器有 `codex`、`claude`、`cursor` 和 `gemini`；其他后端名称使用通用适配器。可执行文件默认就是后端的名字，只有 Cursor 默认是 `cursor-agent`。

| 变量格式 | 作用 |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | 可执行文件名或路径；变量中的后端名用大写 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 额外参数，按空白字符切分，不做 shell 引号解析 |
| `CLI_<BACKEND>_MODEL_FLAG` | 覆盖适配器使用的模型参数名 |
| `CLI_<BACKEND>_PROMPT_FLAG` | 覆盖适配器使用的提示词参数名 |

Codex 后端还接受下面这些兼容变量：

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` 和 `CLI_CODEX_REASONING_EFFORT` 的优先级高于它们的 `CODEX_` 别名。压缩仍然需要它自己可用的提供商。

## 切换模型

只覆盖本次调用：

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

修改当前会话：

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

或者修改 `[model].name` 来改变持久的默认值。角色配置和压缩配置可以覆盖主配置，具体见[配置](03-configuration.zh-cn.md#模型配置与用途)。

## 诊断提供商设置

查看已加载的设置，并做一次小的提供商请求：

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` 会把 Octomind 登录状态和手动导出的网关密钥分开报告。它列出的凭据行并不完整，还包含旧的 Google 和 AWS 变量名；实际需要什么输入，请以下面的提供商参考为准。配置校验只检查配置和模型名称，不检查远程认证或账户权限。

常见的失败情况：

- `Invalid model format`：请把 `provider:model` 的两部分都写上。
- `Unsupported provider`：请使用下面提供商参考里列出的前缀。
- 缺少凭据：为所选前缀设置对应变量，或者运行 `octomind login` 使用默认的 Octomind hub。
- Octomind hub 拒绝你的密钥：强制重新登录，替换这台机器上保存的凭据：

```bash
octomind login --force
```

## 提供商参考

下表反映的是 `Cargo.lock` 中锁定的 `octolib` 0.62.3。端点变量是可选的覆盖项。

| 提供商 | 前缀 | 凭据和路由变量 | 端点覆盖 |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | 用 `octomind login chatgpt` 登录；使用你的 ChatGPT 套餐 | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` 或 `GOOGLE_APPLICATION_CREDENTIALS`；可选 `GOOGLE_VERTEX_PROJECT_ID`、`GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`；可选 `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` 和 `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` 或 `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`；可选 `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`，缺少时回退到 `MODEL_API_KEY` | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | 需要时设置 `OCTOHUB_API_KEY` | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` 为可选 | `OLLAMA_API_URL` |
| 本地兼容 OpenAI 的端点 | `local` | `LOCAL_API_KEY` 为可选 | `LOCAL_API_URL` |

过去使用的 `google:` 前缀在当前的提供商工厂里已经不被接受；请使用 `google-vertex:` 或 `google-studio:`。`kimi:` 前缀是 `moonshot:` 的别名，使用 `MOONSHOT_API_KEY`。

对于其他前缀，按照上面同样的“导出凭据并修改配置”步骤操作，换成对应的变量和模型即可。只有当相关变量不存在时，OpenRouter 的署名信息才默认使用 `Octomind` 和 `https://octomind.run`：

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## 另请参阅

- [配置](03-configuration.zh-cn.md)：模型配置与优先级
- [环境变量](../reference/04-environment-variables.zh-cn.md)：更完整的运行时变量参考
- [压缩](08-compression.zh-cn.md)：压缩配置的行为
