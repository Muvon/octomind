# 定时的 AI 智能体任务与定时消息

在一个正在运行的会话里，你可以使用内置的 `schedule` 工具或 `/schedule` 命令来设置提醒、做周期性检查和安排后续工作。本指南涵盖交互式定时、守护进程运行方式，以及如何恢复已保存的定时任务。

## 快速上手

启动一个交互式会话，然后直接添加一条提醒：

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

在交互式命令行会话中，你的角色会得到 `orchestration` 服务器的 `schedule` 和 `monitor` 工具，除非该角色是用 `tap create` 创建的，或你的全局 `mcp.allowed_tools` 排除了它们。非交互式会话、ACP 会话和 WebSocket 会话只给角色授权的内容；默认的 `assistant` tap 智能体包含 orchestration。`/schedule` 命令直接分派给调度器，不需要让 AI 去调用工具。

对 AI 工具来说，`command="add"` 必须带上 `message`。如果 `when` 和 `every` 都省略，默认就是在下一次空闲时触发一次。带时间的 `every`（例如 `"10m"`）还要求同时给出 `when`，用来指定第一次触发的时间。

## 安排后续工作

下面的对话记录展示的是提示词内容和 AI 工具参数，并不是可以直接执行的 shell 命令。定时消息会进入会话的收件箱（待处理消息的队列），等到回复循环能够处理它时才会被处理；它不会打断正在进行中的模型回复。它会保留“来自定时任务”的来源元数据，并且不会取代当前正在进行的人类任务。

### 基础用法：下一次空闲时触发（默认）

最简单的定时任务完全不指定时间：只要会话一进入空闲状态（也就是没有正在运行的 tap 或分离的 shell 任务），它就会触发：

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### 基础用法：定时提醒

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### 按一天中的时刻安排

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

如果今天这个时刻已经过了，它会在明天触发。

### 指定绝对日期时间

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### 空闲时重复

使用 `every="idle"` 可以让任务在**每一次**空闲时都触发，而不只是第一次：

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

空闲触发不能和钟点时间混用：把基于时间的 `when`（例如 `"in 5m"`）和 `every="idle"` 一起传入，或者把基于时间的 `every` 和 `when="idle"` 一起传入，都会被拒绝并报错。要么两个字段都使用 idle 关键字，要么把不需要的那个省略掉。

### 周期性检查

请用 `every` 实现原生的重复触发，而不要让模型在每次触发时再新建一个一次性任务：

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

角色需要拥有能够查看你的 CI 服务的工具。定时功能提供的只是那条后续消息，并不提供这些工具。重复任务保持同一个固定的 ID，会一直持续到被删除或改成一次性任务为止。如果处理速度跟不上，下一次触发会跳过错过的那些间隔，而不会一下子补发一大串。请在每个周期性任务里都写明停止条件。

如果想盯住某个进程的实时输出，请使用 `monitor` 工具而不是定时器，参见[事件驱动智能体](02-event-driven-agent.zh-cn.md)。分离的 shell 任务本来就会通过收件箱送达完成通知。

## 管理定时任务

请使用 `list` 返回的 ID；下面对话记录里的 ID 只是示例，需要换成你自己的。

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### 直接控制：`/schedule` 斜杠命令

同样的操作也以会话命令的形式提供，因此你可以不经过 AI，直接列出、添加、编辑和删除定时任务：

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

包含多个单词的值必须加引号（例如 `when="in 1h 30m"`、`message='hello world'`）。完整说明请参阅[会话命令](../reference/02-session-commands.zh-cn.md)。

## 让守护进程持续运行

可以和守护进程模式结合起来，用于长时间运行的自动化工作流。如果你是跟着快速上手一步步做的，请先退出交互式会话，然后再复用它的名字：

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

然后用 `octomind send` 通过会话套接字给它发一条设置消息：

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

AI 可以添加一个带 `when="in 30m"` 和 `every="30m"` 的条目。无论定时队列里有没有内容，`--daemon` 会话都会一直存活，因此它会无限期地持续触发这些条目。`octomind send` 是怎样把消息送到一个运行中会话的，请参阅[守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)。

## 持久化与常见问题

**关掉 Octomind 之后定时任务还会运行吗**？不会。定时任务的改动和触发会尽力向会话的压缩 `.jsonl.zst` 日志里写入一份 `SCHEDULE_SNAPSHOT`。恢复会话时会还原最新一份可读取的快照，但在进程停止期间不会执行任何工作。请按名字恢复：

```bash
octomind run --resume project-monitor
```

**为什么管道方式的运行迟迟不退出**？在没有 `--daemon` 的情况下，只要还有定时任务、监视器、tap 运行或分离的 shell 任务存在，非交互式运行就会一直等待。因此一个周期性定时任务可以让它无限期地活着。交互式会话和守护进程运行则与定时队列无关，本来就会一直存活。不需要的重复任务，请用从 `/schedule` 或 `schedule(command="list")` 得到的 ID 删除掉。

**为什么 `every="10m"` 会被拒绝**？请加上 `when="in 10m"` 来指定第一次触发时间。不要把钟点时间和 `every="idle"` 混在一起，也不要把 `when="idle"` 和带时间的间隔混在一起。一天请写成 `24h`，因为 `1d`、`1w` 和 `10min` 都是无效写法。

**为什么空闲重复任务一直在发提示词**？它可以在自己引发的回复结束之后再次触发；它实际上是一个自主循环，而不是定时器。请把它删除，或者用 `edit ... every="none"` 让它只保留下一次空闲触发。

**能把一个定时条目改成空闲条目吗**？可以，`edit` 接受 `when="idle"`。如果条目按时间重复，还要传 `every="idle"` 或 `every="none"`：

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**使用的是哪个时区**？使用运行中进程的本地时区。已经过去的钟点时间会顺延到明天；已经过去的绝对日期时间则视为已经到期。无法唯一确定的本地时间会被拒绝。

ACP 和 WebSocket 也各自带有定时任务和收件箱的监视器，用来投递定时条目和空闲条目。请保持它们的会话连接和进程一直存活，因为定时功能并不是一个外部的 cron 服务。

## 时间格式参考

| 格式 | 示例 | 说明 |
|--------|---------|-------------|
| 空闲 | `idle` | 在会话下一次空闲时触发（没有正在运行的 tap 或 shell 作业） |
| 立即 | `now` | 在调度器的下一个节拍触发 |
| 相对时间 | `in 5m` | 从现在起若干分钟 |
| 相对时间 | `in 2h` | 从现在起若干小时 |
| 相对时间 | `in 1h30m` | 小时和分钟组合 |
| 相对时间 | `in 90s` | 从现在起若干秒 |
| 相对时间 | `in 2h 30m 10s` | 完整组合（空格可有可无） |
| 当天时刻 | `9am` | 只写小时的 12 小时制（分和秒默认为 0） |
| 当天时刻 | `15:30` | 24 小时制（若已过去则为明天） |
| 当天时刻 | `3:30pm` | 12 小时制（若已过去则为明天） |
| 绝对时间 | `2030-03-30 15:30` | 确切的日期和时间 |

相对时长只接受 **h**（小时）、**m**（分钟）和 **s**（秒），可以任意组合（`90s`、`10m`、`1h30m`、`2h 30m 10s`）。没有表示天或周的单位，所以 `1d` 是无效的。

重复条目的 `every` 字段使用同样的 `h`/`m`/`s` 时长语法（例如 `every="10m"`、`every="1h30m"`）；它先在 `when` 指定的时间触发一次，然后按这个间隔重复。`every="idle"` 则改为在每次空闲时重复。

实现代码：[定时命令与投递](../../src/mcp/orchestration/schedule/core.rs)、[时间解析与重复](../../src/mcp/orchestration/schedule/storage.rs)以及[斜杠命令解析](../../src/session/chat/session/commands/schedule.rs)。

## 另请参阅

- [会话命令](../reference/02-session-commands.zh-cn.md)
- [守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)
- [事件驱动智能体](02-event-driven-agent.zh-cn.md)
- [长时间开发](08-long-running-development.zh-cn.md)