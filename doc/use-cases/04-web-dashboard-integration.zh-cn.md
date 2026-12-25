# Web 仪表盘集成：通过 WebSocket 嵌入 AI 智能体

本指南用来把浏览器仪表盘连接到 Octomind 的 WebSocket 服务器，在你的 Web 前端中嵌入 AI 智能体。
它为前端开发者涵盖会话建立、请求完成、媒体引用和部署边界。

## 启动服务器

在助手要处理的代码检出目录中运行，并先配置好提供商凭据。

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` 默认为 `127.0.0.1`，`--port`（简写 `-p`）默认为 `8080`，所以直接运行 `octomind server` 会绑定到
`ws://127.0.0.1:8080`。可选的位置参数 `TAG` 选择一个 tap 智能体，例如 `assistant` 或
`developer`；省略它则使用根级 `default`。纯名称只有在本地 `[[roles]]` 中显式定义时才能解析；
未知的本地角色和缺失的 tap 智能体会导致解析或会话初始化失败。

```bash
octomind server -p 8080
```

因为仪表盘从浏览器连接，你必须把页面的源列入白名单——服务器会拒绝任何带未列出的 `Origin` 头的握手：

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

每个源传一次 `--allow-origin`。为什么这一步不能省，见[浏览器源](../integration/01-websocket-server.zh-cn.md#浏览器来源)。

对于在同一主机上提供 `https://ai.yourcompany.com` 的生产代理，让后端保持在回环地址上：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> 服务器会强制执行精确的浏览器源白名单，但它不提供用户认证、授权或 TLS。任何能连到套接字的许可客户端，
> 都可以用进程共享的凭据驱动会话。非本地部署要放在提供 TLS 和认证的反向代理之后。

## 配置生产代理

这个 nginx 示例假定你的证书、密码文件和前端构建产物已经在所示路径上。把域名和路径换成你的部署值。
页面要从上面允许的同一个源提供；浏览器连接到 `wss://ai.yourcompany.com/ws`。

```nginx
# /etc/nginx/sites-available/octomind
server {
    listen 443 ssl;
    server_name ai.yourcompany.com;

    ssl_certificate /etc/letsencrypt/live/ai.yourcompany.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/ai.yourcompany.com/privkey.pem;

    auth_basic "Octomind";
    auth_basic_user_file /etc/nginx/octomind.htpasswd;

    # WebSocket proxy
    location /ws {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # Static frontend
    location / {
        root /var/www/dashboard;
        try_files $uri /index.html;
    }
}
```

## 用 JavaScript 连接

在从允许的源提供的页面中运行下面代码。除非你传入已保存的名称，否则每次调用都会创建一个新会话。它每个连接处理一个前台请求；
对于会定时或委派后台工作的会话，要保留一个长期存活的事件消费者。关闭套接字不等于协议层面的取消请求。

```javascript
function askOctomind(url, question, requestedSession) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let activeSession = '';
    let promptSent = false;
    let settled = false;
    const parts = [];
    const timer = setTimeout(() => finish(new Error('Timed out waiting for the server')), 600000);

    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      ws.close();
      if (error) reject(error);
      else resolve({ sessionId: activeSession, answer: parts.join('\n') });
    }

    ws.onopen = () => ws.send(JSON.stringify({
      type: 'session', request_id: 'session-1', session_id: requestedSession,
    }));

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'error') {
          finish(new Error(msg.message));
          return;
        }
        // The welcome has no session_id; ack is receipt, not completed setup.
        if (msg.type === 'status' && msg.session_id && !msg.data && !promptSent) {
          activeSession = msg.session_id;
          promptSent = true;
          ws.send(JSON.stringify({
            type: 'message', request_id: 'question-1',
            session_id: activeSession, content: question,
          }));
        } else if (msg.session_id === activeSession) {
          if (msg.type === 'assistant') parts.push(msg.content);
          if (msg.type === 'tool_use') console.log('tool:', msg.tool, msg.params);
          if (msg.type === 'injected') console.log('inbox:', msg.source_label, msg.content);
          if (msg.type === 'cost' && promptSent) finish();
        }
      } catch (error) {
        finish(error);
      }
    };
    ws.onerror = () => finish(new Error('WebSocket connection failed'));
    ws.onclose = () => finish(new Error('Connection closed before completion'));
  });
}

askOctomind('ws://127.0.0.1:8080', 'Explain how authentication works')
  .then(console.log)
  .catch(console.error);
```

## 执行会话命令

在已建立的连接上，发送不带 `/` 的裸命令名。例如，对于以 `dev-session` 建立的会话：

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

等到一个带 `data` 的 `status`，即表示 `info` 之类的命令完成；命令一般不发出 `cost`。一个消息回合以
`cost` 结束，如果失败，之前会有 `error`；在回合开始前就被拒绝的消息只收到 `error`。
`request_id` 出现在确认、部分错误和结束你的回合的 `cost` 帧上，不出现在 `assistant` 或命令的 `status` 事件上。
每个连接只跟踪一个未完成的操作，并且不要假定每个错误都带关联 ID。

## 发送媒体引用

`session` 确认会声明 `message_attachments_v1`。先通过你自己的后端上传媒体，再发送一条包含文本和附件引用的原子
`message`；本服务器没有上传端点。媒体根目录是 `OCTOMIND_MEDIA_ROOT`（默认 `/home/octo/.octomind/media`），
与 `OCTOMIND_DATA_DIR` 无关。

要用本地图片做测试，使用现有的 `screenshot.png`（最大 5 MiB）。停掉之前的服务器，用同一个媒体根目录重新启动：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

建立 `dev-session` 后发送下面这一帧，把 `size` 换成文件的字节数：

```json
{
  "type": "message",
  "request_id": "image-1",
  "session_id": "dev-session",
  "content": "Explain this screenshot.",
  "attachments": [{
    "id": "ABCDEFGHIJKLMNOPQRSTUVWX",
    "kind": "image",
    "media_type": "image/png",
    "name": "screenshot.png",
    "size": 1024
  }]
}
```

ID 必须恰好是 24 个 ASCII 字母/数字，并且恰好匹配一个名为 `ID.extension` 的普通文件（不能是符号链接）。
图片要求模型支持视觉，视频要求模型支持视频。音频引用会检查可读性，但不会转发给模型。完整的载荷细节见
[附件约定](../integration/01-websocket-server.zh-cn.md#客户端到服务器)。

## 操作多个会话

并发的前台工作使用单独的连接，因为一个连接一次只处理一个请求。上面的辅助函数每次调用打开一个连接，
并省略会话名以得到不同的会话：

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

跨连接时，如果消息或命令发现其会话已加锁，会返回忙碌错误。对同一会话做另一个操作前，先等当前操作完成。
断开连接不会删除会话历史；把返回的 `sessionId` 作为辅助函数的第三个参数即可恢复。会话 ID 不是用户授权边界：
所有客户端共享服务器进程的凭据、文件系统访问权限和已配置的工具。

## 常见问题

- **为什么浏览器握手返回 403**？把页面的确切源（包括协议和端口）加入白名单。没有 `Origin` 头的原生客户端会绕过这项检查；
  白名单并不对它们做认证。
- **为什么先收到确认，后来才失败**？ack 表示收到了已解析并通过校验的输入，不表示其会话存在、拿到了锁或执行成功。
  无效 JSON 或语义校验错误不会得到 ack。
- **为什么回复不完整**？要处理 `error`、套接字提前关闭和客户端超时。一个 `assistant` 事件包含回复的一个块，不一定是一个 token。对运行后台工作的会话要持续读取事件。
  对有后台生产者的会话要持续消费事件。
- **为什么大载荷导致断连**？帧/消息限制和内容校验都使用 10 MiB。序列化后的信封计入传输限制；超大帧可能直接关闭连接，
  而不返回应用层错误。

## 协议消息

| 方向 | 类型 | 用途 |
|-----------|------|---------|
| Client -> Server | `session` | 创建或恢复会话（不调用 AI）。没有 `session_id` 时服务器创建自动命名的会话；带 `session_id` 时，若磁盘上存在该会话则恢复，否则以该名称创建。可选的 `resume`（`stream`、`after`）重放断开的连接错过的输出，并接管会话的输出。 |
| Client -> Server | `message` | 发送用户输入（字段 `content`，最大 10 MiB；可选 `attachments`） |
| Client -> Server | `command` | 执行会话命令（字段 `command`，不带开头 `/` 的裸名称；可选 `args` 数组） |
| Server -> Client | `ack` | 读到已解析并通过校验的客户端输入时的接收确认（`message_type`、可选 `request_id`、可选 `session_id`、`status = "received"`；会话确认还声明 `capabilities`，绑定后还带 `stream` 及其 `stream_seq`，请求恢复时带 `resumed`）。格式错误/无效的输入返回 `error`。 |
| Server -> Client | `assistant` | AI 回复文本（`content`） |
| Server -> Client | `thinking` | 扩展思考（`content`，如果模型支持） |
| Server -> Client | `tool_use` | 正在调用的工具（`tool`、`tool_id`、`server`、`params`） |
| Server -> Client | `tool_result` | 工具执行结果（`tool`、`tool_id`、`server`、`content`、`success`） |
| Server -> Client | `cost` | 会话累计用量/成本；结束一个消息回合（包括失败或取消的回合），以及会话自行启动的每个回合 |
| Server -> Client | `status` | `message` 中的自由格式状态文本（例如连接欢迎语、`Session created: <id>` / `Session resumed: <id>`、命令已执行通知、`Session ended`、`Conversation compressed`）。命令完成状态带 `data`；消息回合以 `cost` 结束。可能带可选的 `session_id`。 |
| Server -> Client | `error` | `message` 中的错误文本，部分失败路径带 `request_id`；不保证一定有 |
| Server -> Client | `mcp_notification` | 从 MCP 服务器转发的通知（`server`、`method`、`params`、可选 `tool_id`） |
| Server -> Client | `skill` | 技能生命周期事件（`action` = activate/use/forget、`name`、可选 `trigger`） |
| Server -> Client | `evolution` | 有据可依的行为生命周期事件（`action`、`id`、`name`、`kind`、`state`、`scope`）；已定义，但目前不发送 |
| Server -> Client | `injected` | 正在加入对话的收件箱输入（`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator、`source_label`、`content`）；在 AI 回复之前发出，让界面能显示是什么触发了它 |

会话产生的每一帧还带有 `stream_seq`（每个流内为 1、2、3 …），因此重新连接的仪表盘可以带 `resume` 绑定，
只渲染错过的部分。

全部字段见 [WebSocket 参考](../integration/01-websocket-server.zh-cn.md)。

## 另请参阅

- [WebSocket 服务器参考](../integration/01-websocket-server.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [事件驱动的 webhook](02-event-driven-agent.zh-cn.md)
