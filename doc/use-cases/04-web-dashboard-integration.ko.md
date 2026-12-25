# 웹 대시보드 연동: WebSocket으로 AI 에이전트 내장

브라우저 대시보드를 Octomind의 WebSocket 서버에 연결해 웹 프런트엔드에 AI 에이전트를 내장하는 가이드입니다. 프런트엔드
개발자를 위한 세션 설정, 요청 완료, 미디어 참조, 배포 경계를 다룹니다.

## 서버 시작

assistant가 작업할 체크아웃에서, 제공업체 자격 증명을 설정한 상태로 실행합니다.

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` 기본값은 `127.0.0.1`, `--port`(축약 `-p`) 기본값은 `8080`이므로 단순 `octomind server`는
`ws://127.0.0.1:8080`에 바인드합니다. 선택 위치 인수 `TAG`는 `assistant`나 `developer` 같은 tap 에이전트를 고릅니다.
생략하면 루트 `default`를 씁니다. 일반 이름은 로컬 `[[roles]]`에 명시적으로 정의한 경우에만 해석하며, 알 수 없는 로컬
역할과 없는 tap 에이전트는 해석이나 세션 초기화에 실패합니다.

```bash
octomind server -p 8080
```

대시보드는 브라우저에서 연결하므로 페이지 origin을 허용 목록에 넣어야 합니다. 서버는 목록에 없는 `Origin` 헤더의
핸드셰이크를 모두 거부합니다.

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

origin마다 `--allow-origin`을 한 번씩 넘기십시오. 선택 사항이 아닌 이유는
[브라우저 origin](../integration/01-websocket-server.ko.md#브라우저-origin)을 참고하십시오.

`https://ai.yourcompany.com`을 제공하는 같은 호스트의 프로덕션 프록시라면 백엔드를 loopback에 두십시오.

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> 서버는 정확한 브라우저 origin 허용 목록을 강제하지만 사용자 인증, 권한 부여, TLS는 제공하지 않습니다. 소켓에 도달할 수 있는 허용 클라이언트는 프로세스의 공유 자격 증명으로 세션을 조작할 수 있습니다. 로컬이 아닌 배포는 TLS와 인증을 제공하는 리버스 프록시 뒤에 두십시오.

## 프로덕션 프록시 설정

이 nginx 예는 인증서, 비밀번호 파일, 프런트엔드 빌드가 표시 경로에 이미 있다고 가정합니다. 도메인과 경로를 배포 값으로
바꾸십시오. 페이지는 위에서 허용한 같은 origin에서 제공하며, 브라우저는 `wss://ai.yourcompany.com/ws`에 연결합니다.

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

## JavaScript에서 연결

허용 origin에서 제공하는 페이지에서 실행하십시오. 저장한 이름을 넘기지 않으면 호출마다 새 세션을 만듭니다. 연결당 전경 요청
하나를 처리하므로, 작업을 예약하거나 백그라운드 위임하는 세션에는 계속 실행되는 이벤트 소비자를 유지하십시오. 소켓 닫기는
프로토콜 취소 요청이 아닙니다.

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

## 세션 명령 실행

연결이 성립한 뒤 `/` 없는 단순 명령 이름을 보냅니다. `dev-session`으로 성립한 세션의 경우:

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

`info` 같은 명령은 `data`가 담긴 `status`를 기다려 완료로 봅니다. 명령은 일반적으로 `cost`를 내지 않습니다. 메시지
턴은 `cost`로 끝나며, 실패했다면 그 앞에 `error`가 옵니다. 턴 시작 전에 거부된 메시지는 `error`만 받습니다.
`request_id`는 확인, 일부 오류, 턴을 끝내는 `cost` 프레임에 나타나며 `assistant`나 명령 `status` 이벤트에는 없습니다.
연결당 진행 중 작업 하나를 추적하고, 모든 오류에 상관 ID가 있다고 가정하지 마십시오.

## 미디어 참조 보내기

`session` 확인은 `message_attachments_v1`을 알립니다. 텍스트와 첨부 참조를 담은 원자적 `message` 하나를 보내기
전에 자체 백엔드로 미디어를 업로드하십시오. 이 서버에는 업로드 엔드포인트가 없습니다. 미디어 루트는
`OCTOMIND_MEDIA_ROOT`(기본 `/home/octo/.octomind/media`)이며 `OCTOMIND_DATA_DIR`과 무관합니다.

로컬 이미지 픽스처에는 존재하는 `screenshot.png`(최대 5 MiB)를 쓰십시오. 앞의 서버를 멈추고 같은 미디어 루트로 다시
시작합니다.

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

`dev-session`을 성립한 뒤 이 프레임을 보내며 `size`를 파일 바이트 수로 바꾸십시오.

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

ID는 ASCII 문자/숫자 정확히 24자여야 하고, `ID.extension` 이름의 일반(심볼릭 링크 아닌) 파일 정확히 하나와 일치해야
합니다. 모델은 이미지에는 vision, 동영상에는 video를 지원해야 합니다. 오디오 참조는 읽을 수 있는지 확인하지만 모델에
전달하지 않습니다. 전체 페이로드는 [첨부 규약](../integration/01-websocket-server.ko.md#클라이언트에서-서버로)을 참고하십시오.

## 여러 세션 운영

동시 전경 작업에는 별도 연결을 쓰십시오. 연결 하나는 한 번에 요청 하나를 처리하기 때문입니다. 위 도우미는 호출마다 연결을 열고
세션 이름을 생략해 서로 다른 세션을 얻습니다.

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

여러 연결을 쓸 때 잠긴 세션에 보낸 메시지나 명령은 busy 오류를 반환합니다. 같은 세션의 다른 작업 전에 완료를 기다리십시오. 연결을 끊어도
세션 기록은 삭제되지 않으며, 반환된 `sessionId`를 도우미의 세 번째 인수로 넘겨 재개합니다. 세션 ID는 사용자 권한 경계가
아닙니다. 모든 클라이언트가 서버 프로세스의 자격 증명, 파일 시스템 접근, 설정 도구를 공유합니다.

## 자주 묻는 질문

- **브라우저 핸드셰이크가 왜 403인가요?** 스킴과 포트를 포함해 페이지의 정확한 origin을 허용하십시오. `Origin` 헤더가 없는
  네이티브 클라이언트는 이 검사를 우회하며, 허용 목록은 그들을 인증하지 않습니다.
- **실패 전에 왜 ack가 왔나요?** ack는 파싱·검증된 입력을 받았다는 뜻이지, 세션 존재, 잠금 획득, 실행 성공이 아닙니다. 잘못된
  JSON이나 의미 검증 오류는 ack가 없습니다.
- **답이 왜 불완전한가요?** `error`, 조기 소켓 종료, 클라이언트 시간 초과를 처리하십시오. `assistant` 이벤트는 답의
  블록 하나를 담으며 토큰 하나라는 보장은 없습니다. 백그라운드 작업이 도는 세션은 이벤트를 계속 읽으십시오.
- **큰 페이로드가 왜 끊겼나요?** 프레임/메시지 한도와 내용 검증 모두 10 MiB입니다. 직렬화 봉투가 전송 한도에 포함되며, 너무
  큰 프레임은 애플리케이션 오류 없이 연결을 닫을 수 있습니다.

## 프로토콜 메시지

| 방향 | 타입 | 용도 |
|-----------|------|---------|
| Client -> Server | `session` | 세션 생성 또는 재개(AI 호출 없음). `session_id`가 없으면 서버가 자동 이름 세션을 만들고, 있으면 디스크에 있을 때 재개하고 없으면 그 이름으로 생성. 선택 `resume`(`stream`, `after`)은 끊긴 연결이 놓친 출력을 다시 보내고 세션 출력을 인계. |
| Client -> Server | `message` | 사용자 입력 전송(필드 `content`, 최대 10 MiB, 선택 `attachments`) |
| Client -> Server | `command` | 세션 명령 실행(필드 `command`, 앞 `/` 없는 단순 이름, 선택 `args` 배열) |
| Server -> Client | `ack` | 파싱·검증한 클라이언트 입력을 읽었을 때의 접수 확인(`message_type`, 선택 `request_id`, 선택 `session_id`, `status = "received"`. session ack는 `capabilities`도 알리고, 바인드되면 `stream`과 `stream_seq`, resume을 요청하면 `resumed`). 형식이 잘못된 입력은 대신 `error`. |
| Server -> Client | `assistant` | AI 응답 텍스트(`content`) |
| Server -> Client | `thinking` | 확장 thinking(`content`, 모델이 지원하면) |
| Server -> Client | `tool_use` | 호출 중인 도구(`tool`, `tool_id`, `server`, `params`) |
| Server -> Client | `tool_result` | 도구 실행 결과(`tool`, `tool_id`, `server`, `content`, `success`) |
| Server -> Client | `cost` | 누적 세션 사용량/비용. 메시지 턴(실패하거나 취소한 턴 포함)과 세션이 스스로 시작한 각 턴을 끝냄 |
| Server -> Client | `status` | `message`의 자유 형식 상태 텍스트(연결 환영, `Session created: <id>` / `Session resumed: <id>`, 명령 실행 알림, `Session ended`, `Conversation compressed` 등). 명령 완료 status는 `data`를 담으며, 메시지 턴은 `cost`로 끝남. 선택 `session_id`. |
| Server -> Client | `error` | `message`의 오류 텍스트. 일부 실패 경로에 `request_id`(보장 안 됨) |
| Server -> Client | `mcp_notification` | MCP 서버에서 전달한 알림(`server`, `method`, `params`, 선택 `tool_id`) |
| Server -> Client | `skill` | 스킬 수명 주기 이벤트(`action` = activate/use/forget, `name`, 선택 `trigger`) |
| Server -> Client | `evolution` | 근거 있는 동작 수명 주기 이벤트(`action`, `id`, `name`, `kind`, `state`, `scope`). 정의되어 있지만 현재는 보내지 않음 |
| Server -> Client | `injected` | 대화에 추가 중인 inbox 입력(`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`). AI 응답 직전에 내보내 UI가 발동 원인을 보여 줄 수 있음 |

세션이 내는 모든 프레임은 `stream_seq`(스트림별 1, 2, 3 …)도 담으므로, 재연결한 대시보드는 `resume`으로 바인드해 놓친
것만 렌더할 수 있습니다.

전체 필드는 [WebSocket 레퍼런스](../integration/01-websocket-server.ko.md)를 참고하십시오.

## 함께 보기

- [WebSocket 서버 레퍼런스](../integration/01-websocket-server.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [이벤트 기반 웹훅](02-event-driven-agent.ko.md)
