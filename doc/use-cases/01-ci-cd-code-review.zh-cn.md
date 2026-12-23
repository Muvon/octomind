# CI/CD 流水线中的自动化 AI 代码审查

本指南把 Octomind 审查加入 CI 流水线，内容包括通过 stdin 传入提示词、获取结构化的审查结果，以及为拉取请求设置 shell 门禁。

## 开始使用

按照[安装指南](../usage/01-installation.zh-cn.md)安装 Octomind，并确保 CI 运行器上有 `git` 和 `jq`。先在本地完成认证，再把生成的 `OCTOHUB_API_KEY` 保存到 CI 的密钥管理器中：

```bash
octomind login
```

登录时的输出会指出哪个文件包含这个密钥。出厂的主模型是 `octohub:auto`，请在运行器环境中以 `OCTOHUB_API_KEY` 注入该密钥。`run` 的位置参数只接受角色或 tap 标签，提示词则通过 stdin 传入。

## 选择输出格式

下文的所有内容都取决于两个事实，需要先说清楚：

1. **`--format plain` 是给人阅读的输出，不是数据。** 默认情况下，assistant 回复会用 `─────` 水平线框起来，并按 markdown 渲染；如果输出环境支持，还会加上终端样式。它不能作为 `jq` 的输入。
2. **`--format jsonl` 是供机器读取的输出格式。** 它输出一个由带类型标签的 JSON 对象组成的*流*，每行一个对象，类型包括 `assistant`、`cost`，以及在相应情况发生时出现的 `thinking`、`tool_use`、`tool_result`、`status`。它并不是单个 JSON 对象。要得到模型的回答，需要从流中过滤出 `assistant` 行。

> **结构化输出：** `octomind run --schema <PATH>` 会加载一个 JSON Schema，并要求解析出的模型支持按 schema 约束输出。传输方式仍由 `--format jsonl` 决定：模型的回复出现在 JSONL 流的 `assistant` 事件中。同时会要求提供商严格执行该 schema。

> **关于智能体：** 下面的命令使用 `developer` 这个 tap 智能体。它随内置的默认 tap `muvon/tap` 提供，该 tap 在首次使用时自动克隆，之后每次解析时会尝试更新。参见 [Tap 系统](../integration/04-tap-system.zh-cn.md)。

### 基础：从 stdin 审查

检出拉取请求的 head，并拉取目标分支。示例使用的是 `origin/main`，如果你的目标引用不同，请相应替换。如果是浅检出，需要拉取足够多的历史记录，让 Git 能够找到共同祖先。`git diff origin/main...HEAD` 中的三个点表示把这个共同祖先与 `HEAD` 进行比较，因此只在目标分支上做的改动不会进入审查范围。

在非交互模式下，Octomind 从 stdin 这一个流中读取**整条**消息。不要把管道和 here-string（`<<<`）混用，因为两者中只有一个能到达 stdin，另一个会被静默丢弃。请把包括 diff 在内的整个提示词拼好，再通过管道一次性传入：

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

`--format plain` 的输出带有边框，还可能带有终端样式，供人阅读日志没有问题。如果要用程序提取回答，请使用 JSONL。

## 配置结构化审查

创建一个 schema 文件，用 `--schema` 传入，以 `--format jsonl` 运行，然后从输出流中取出最后一个 `assistant` 的内容：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

把它保存为仓库根目录下的 `review-schema.json`。再把下面的脚本保存为 `ci-review.sh`：

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## 运行 CI 门禁

在仓库根目录运行脚本，并把 CI 任务配置为在脚本以非零状态退出时失败。

```bash
bash ci-review.sh
```

当审查结果要求修改，或者存在严重级别为 `error` 的问题时，脚本以状态 1 退出。`set -euo pipefail` 还会让命令、提供商和 JSON 解析方面的失败使任务失败。单纯给人阅读的 `--format plain` 审查不会根据发现的问题拦截流水线。

多步骤审查请参阅[自定义开发工作流](03-custom-development-workflow.zh-cn.md)。

## 保持 CI 日志整洁

可以通过以下方式让 CI 输出保持整洁：

- 非交互模式（`--format plain`/`jsonl` 加管道 stdin）不会显示旋转图标或动画，它们只出现在交互式终端中。
- 在配置中设置 `log_level = "none"`（或运行 `octomind config --log-level none`），可以关闭信息类日志。
- 使用 `--sandbox` 参数（或在配置中设置 `sandbox = true`）限制文件系统写入。操作系统策略允许写入工作树，以及沙箱实现中说明的、因平台而异的状态路径和临时路径。Octomind 能使用的不只是你传入的 diff，还包括已配置的文件工具和 shell 工具。

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

沙箱在受支持的 Linux/macOS 系统上限制写入。除检出目录外，它还允许写入状态路径，并不会让检出目录变为只读。在不支持的平台上，它会发出警告，然后在没有写入限制的情况下继续运行；在 Linux 上，如果 Landlock 不可用，也可能在不强制执行限制的情况下继续运行。

## 常见问题

- **为什么 stdin 看起来是空的？** 请通过管道传入非空的提示词。diff 可能为空，因此即使没有任何文件改动，也要带上指令。当 stdin 是终端时，`--format` 会失败，除非使用守护进程模式。
- **为什么 `jq` 失败？** 请把 JSONL 当作流来解析，选出最后一条 `assistant` 回复，再解析它的 `content`。不要把多条 assistant 回复拼接在一起，也不要把带边框的 plain 输出交给 `jq`。
- **为什么 schema 请求失败？** 解析出的模型必须支持结构化输出，提供商也必须接受你的 schema。`--schema` 从文件中读取一个 JSON 对象，它不会把 plain 传输方式变成 JSONL。

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [自定义开发工作流](03-custom-development-workflow.zh-cn.md)
