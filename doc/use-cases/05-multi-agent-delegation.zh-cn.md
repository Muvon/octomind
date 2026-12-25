# 把工作委派给 tap 角色

给协调者授予 orchestration 服务器和 `orchestration:tap` 工具，让它能在后台运行已安装的角色并读取回复。

要启动已安装的角色，调用 `tap`：

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind 把提示词匹配到最合适的已安装智能体并启动它；回复给出匹配到的 `role` 和
`title`。如果没有合适的智能体，`run` 不启动任何东西，而是返回列出最接近者的错误。如果用户或你的指令指定了角色，
直接在 `role` 中传该确切名称。它不必出现在建议里；Tap
要么启动所请求的角色，要么说明无法启动的原因。

`run` 在后台启动并返回其 ID。它结束时，结果会作为一条带 ID 和角色标签的新消息进入你的会话。用以下参数查看、
发消息、恢复或停止它：

```json
{"action": "list"}
```

智能体运行时，可以为它下一个可用回合发送后续消息。它继续处理当前回合，
并在同一对话中收到排队的消息：

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

它结束后，用 `run` 恢复：

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

声明了 `orchestration` 能力的智能体可以启动自身副本：把 `role` 设为自己的名称，或在它无法访问其他智能体时省略 `role`。加 `"readonly": true` 可启动只读副本，用于侦察或审查而不改文件。多个可写副本可同时在不重叠的文件上运行。副本不能再启动副本。

`list` 列出当前会话中的运行，而不是已安装角色目录。后续调用省略 `session` 会启动一个全新智能体。恢复仍在运行的 tap 会返回忙碌错误。

匹配需要本地嵌入模型就绪，它出错时 `run` 返回错误。模糊的提示词可能匹配不到任何智能体。`capability`
动作则不同：它打开你的提示词需要的工具，从不启动智能体。如果什么都没匹配到，它返回空列表而不是错误：

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## 为单个会话创建专家智能体

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` 返回形如 `<namespace>:<name>` 的标签。基础 tap 角色在自己的命名空间中创建；本地配置中的角色在 `personal` 命名空间中创建。变体、副本和只读运行不能创建角色。

用 `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}` 运行返回的标签。
该角色为创建它的会话私有。如果省略 `tools`，该角色就没有任何工具。`tools` 指定创建者当前可调用的工具；orchestration、runtime 和本地服务器的工具以及 `code`、`search_tools`、`context` 不能授予。可选的 `model` 覆盖模型。在会话中再次创建同名角色会替换定义。

个人 tap 是 Octomind 拥有的本地文件夹，位于 `<data dir>/personal-tap/`。它不是 Git 克隆，也从不从 Git 更新。保存的角色位于其中的 `agents/<namespace>/<name>.toml`。

要让角色在以后的会话中可用，把它保存到个人 tap。不会显示批准提示：
`{"action":"persist","role":"RETURNED_TAG"}`。
之后的会话能找到保存的角色：`run` 能匹配它，`role` 能指名它。再次保存会覆盖之前的保存。当另一个 tap 提供该标签时会被拒绝。

保存的角色保留创建时固定的工具列表。如果要修改提示词或工具，请用同一个名称重新创建，然后再次执行 persist。个人 tap 中已保存的名称可以重新创建；在再次保存前使用会话副本。

要删除保存的角色，使用 `{"action":"unpersist","role":"RETURNED_TAG"}`。只能删除你自己命名空间中的角色。

工作目录和只读模式是每次运行的设置，并不属于角色定义。

## 另请参阅

- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [角色](../usage/06-roles.zh-cn.md)
- [自定义开发工作流](03-custom-development-workflow.zh-cn.md)
- [事件驱动 webhook](02-event-driven-agent.zh-cn.md)
