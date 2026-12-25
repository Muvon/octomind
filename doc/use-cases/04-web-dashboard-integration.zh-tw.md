# 網頁儀表板整合：透過 WebSocket 嵌入 AI 代理

本指南說明如何把瀏覽器中的儀表板接到 Octomind 的 WebSocket 伺服器，並在你的網頁前端嵌入 AI 代理。內容涵蓋前端開發者需要知道的工作階段建立、如何判斷請求已經完成、媒體參照，以及部署時的安全邊界。

## 啟動伺服器

請先設定好供應商憑證，然後在你希望助理處理的那份程式碼工作目錄（checkout）中啟動伺服器。

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` 預設為 `127.0.0.1`，`--port`（簡寫 `-p`）預設為 `8080`，所以單純的 `octomind server` 會綁定到 `ws://127.0.0.1:8080`。選用的 `TAG` 位置引數可選取 tap 代理，例如 `assistant` 或 `developer`；省略時使用根設定的 `default`。一般名稱只有在本機 `[[roles]]` 中明確定義時才能解析；未知的本機角色和找不到的 tap 代理會造成解析或工作階段初始化失敗。

```bash
octomind server -p 8080
```

由於儀表板是從瀏覽器連線的，你必須把頁面的來源（origin）加入允許清單；只要握手請求帶有未列出的 `Origin` 標頭，伺服器就會拒絕：

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

每個來源各傳一次 `--allow-origin`。為什麼這不是選用的，請見[瀏覽器來源](../integration/01-websocket-server.zh-tw.md#瀏覽器來源)。

如果同一台主機上的正式環境代理伺服器對外提供 `https://ai.yourcompany.com`，請讓後端只監聽回送位址（loopback）：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> 伺服器會嚴格比對瀏覽器來源的允許清單，但不提供使用者身分驗證、授權或 TLS。任何獲准且連得到這個 socket 的用戶端，都可以用伺服器行程的共用憑證操作工作階段。如果部署對象不限於本機，請把伺服器放在會提供 TLS 和身分驗證的反向代理伺服器後面。

## 設定正式環境代理伺服器

這個 nginx 範例假設你的憑證、密碼檔和前端建置檔案已經放在範例中寫的路徑。請把網域和路徑換成你實際部署的值。網頁要從上面允許的同一個來源提供；瀏覽器會連到 `wss://ai.yourcompany.com/ws`。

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

## 從 JavaScript 連線

在由允許的來源提供的頁面中執行。除非你傳入已儲存的名稱，否則每次呼叫都建立新的工作階段。它每個連線只處理一個前景請求；會排程或委派背景工作的工作階段，請保留一個長時間運作的事件接收端。關閉 socket 並不是協定層的取消請求。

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

## 執行工作階段指令

在已建立的連線上，送出不含 `/` 的指令名稱。例如對建立為 `dev-session` 的工作階段：

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

像 `info` 這類指令，請等到帶有 `data` 的 `status` 才算完成；指令通常不會發出 `cost`。訊息回合以 `cost` 結束，如果失敗會先送出 `error`；在回合開始前就被拒絕的訊息只會收到 `error`。`request_id` 出現在確認回應、部分錯誤，以及結束你這個回合的 `cost` 訊框上，但不會出現在 `assistant` 或指令 `status` 事件上。每個連線請只追蹤一個尚未完成的操作，也不要假設每個錯誤都帶有關聯 ID。

## 傳送媒體參照

`session` 確認回應會宣告 `message_attachments_v1`。請先透過你自己的後端上傳媒體，再送出一則包含文字和附件參照的不可分割 `message`；本伺服器沒有上傳端點。媒體根目錄是 `OCTOMIND_MEDIA_ROOT`（預設 `/home/octo/.octomind/media`），與 `OCTOMIND_DATA_DIR` 無關。

要用本機圖片測試，請使用現有的 `screenshot.png`（最多 5 MiB）。停掉先前的伺服器，用同一個媒體根目錄重新啟動：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

建立 `dev-session` 後送出這個訊框，把 `size` 換成檔案的位元組數：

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

ID 必須恰好是 24 個 ASCII 字母或數字，而且只能對應到一個名為 `ID.extension` 的一般檔案（不能是符號連結）。傳送圖片時，模型必須支援視覺輸入；傳送影片時，模型必須支援影片輸入。系統會檢查音訊參照是否可以讀取，但不會把它轉送給模型。承載資料的完整細節請參閱[附件約定](../integration/01-websocket-server.zh-tw.md#用戶端到伺服器)。

## 操作多個工作階段

並行的前景工作請使用不同的連線，因為一個連線一次只處理一個請求。上面的輔助函式每次呼叫開一個連線，並省略工作階段名稱以取得不同的工作階段：

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

跨連線操作時，如果某則訊息或指令發現它的工作階段已被鎖定，伺服器會回傳忙碌錯誤。請等前一個操作完成後，再對同一個工作階段執行其他操作。中斷連線並不會刪除工作階段的歷史紀錄；把回傳的 `sessionId` 當作輔助函式的第三個引數傳入，就可以接續該工作階段。工作階段 ID 並不是使用者之間的授權邊界：所有用戶端都共用伺服器行程的憑證、檔案系統存取權和已設定的工具。

## 常見問題

- **為什麼瀏覽器握手回傳 403？** 請允許頁面的完整來源，包括通訊協定和連接埠。沒有 `Origin` 標頭的原生用戶端會略過此檢查；允許清單並不會驗證它們的身分。
- **為什麼先收到 ack，之後卻失敗了？** ack 只代表伺服器收到了一筆通過解析和驗證的輸入，並不代表工作階段存在、已取得鎖定，或執行成功。無效的 JSON 和語意驗證錯誤不會收到 ack。
- **為什麼回覆不完整？** 請處理 `error`、socket 提早關閉和用戶端逾時。一個 `assistant` 事件帶的是回覆中的一個區塊，不一定是單一 token。執行背景工作的工作階段，請持續讀取事件。
- **為什麼大型承載資料會造成斷線？** 訊框／訊息上限和內容驗證都是 10 MiB。序列化後的封裝計入傳輸上限；過大的訊框可能直接關閉連線，而沒有應用層錯誤。

## 協定訊息

| 方向 | 類型 | 用途 |
|-----------|------|---------|
| 用戶端 -> 伺服器 | `session` | 建立或接續工作階段（不會呼叫 AI）。沒有提供 `session_id` 時，伺服器會建立一個自動命名的工作階段；有提供 `session_id` 時，如果磁碟上有該工作階段就接續它，否則以這個名稱建立新的。選用的 `resume`（`stream`、`after`）會重播連線中斷期間漏掉的輸出，並接手該工作階段的輸出。 |
| 用戶端 -> 伺服器 | `message` | 傳送使用者輸入（欄位 `content`，最多 10 MiB；選用 `attachments`） |
| 用戶端 -> 伺服器 | `command` | 執行工作階段指令（欄位 `command`，不含開頭 `/` 的名稱；選用 `args` 陣列） |
| 伺服器 -> 用戶端 | `ack` | 讀到已解析、已驗證的用戶端輸入時的收件確認（`message_type`，選用 `request_id`、`session_id`，`status = "received"`；session 的 ack 也會宣告 `capabilities`，綁定後還有 `stream` 及其 `stream_seq`，要求接續時另有 `resumed`）。格式錯誤或無效的輸入改回傳 `error`。 |
| 伺服器 -> 用戶端 | `assistant` | AI 的回應文字（`content`） |
| 伺服器 -> 用戶端 | `thinking` | 延伸思考（`content`，若模型支援） |
| 伺服器 -> 用戶端 | `tool_use` | 正在呼叫的工具（`tool`、`tool_id`、`server`、`params`） |
| 伺服器 -> 用戶端 | `tool_result` | 工具執行結果（`tool`、`tool_id`、`server`、`content`、`success`） |
| 伺服器 -> 用戶端 | `cost` | 工作階段累計用量／費用；結束一個訊息回合（包括失敗或取消的回合），以及工作階段自行啟動的每個回合 |
| 伺服器 -> 用戶端 | `status` | `message` 中的自由格式狀態文字（例如連線歡迎訊息、`Session created: <id>` / `Session resumed: <id>`、指令已執行的通知、`Session ended`、`Conversation compressed`）。指令完成的狀態帶有 `data`；訊息回合以 `cost` 結束。可能帶有選用的 `session_id`。 |
| 伺服器 -> 用戶端 | `error` | `message` 中的錯誤文字，部分失敗路徑附 `request_id`；不保證一定有 |
| 伺服器 -> 用戶端 | `mcp_notification` | 從 MCP 伺服器轉送的通知（`server`、`method`、`params`、選用 `tool_id`） |
| 伺服器 -> 用戶端 | `skill` | 技能生命週期事件（`action` = activate/use/forget、`name`、選用 `trigger`） |
| 伺服器 -> 用戶端 | `evolution` | 有依據的行為生命週期事件（`action`、`id`、`name`、`kind`、`state`、`scope`）；已定義，但目前不會送出 |
| 伺服器 -> 用戶端 | `injected` | 正要加入對話的收件匣輸入（`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator、`source_label`、`content`）；會在 AI 回應之前送出，讓介面可以顯示是什麼觸發了這次回應 |

工作階段產生的每個訊框也帶有 `stream_seq`（每個串流各自 1、2、3 ……），重新連線的儀表板可以用 `resume` 綁定，只呈現漏掉的部分。

完整欄位請見 [WebSocket 參考](../integration/01-websocket-server.zh-tw.md)。

## 另請參閱

- [WebSocket 伺服器參考](../integration/01-websocket-server.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [事件驅動的 webhook](02-event-driven-agent.zh-tw.md)
