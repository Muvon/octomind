# Integração com painel web: embuta um agente de IA via WebSocket

Use este guia para conectar um painel no navegador ao servidor WebSocket do Octomind e embutir um agente de IA no seu frontend web.
Ele cobre a configuração de sessão, a conclusão de requisições, referências de mídia e limites de implantação para desenvolvedores de frontend.

## Inicie o servidor

Rode a partir do checkout em que o assistente deve trabalhar, com as credenciais do provedor configuradas.

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` é `127.0.0.1` por padrão e `--port` (curta `-p`) é `8080`, então um `octomind server` sem argumentos escuta em
`ws://127.0.0.1:8080`. O argumento posicional opcional `TAG` escolhe um agente de tap como `assistant` ou
`developer`; omita-o para usar o `default` raiz. Um nome simples só resolve quando definido explicitamente em `[[roles]]`
locais; papéis locais desconhecidos e agentes de tap ausentes falham na resolução ou na inicialização da sessão.

```bash
octomind server -p 8080
```

Como o painel conecta a partir de um navegador, você precisa colocar a origem da página na lista permitida — o servidor recusa todo handshake
que traga um cabeçalho `Origin` não listado:

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

Passe `--allow-origin` uma vez por origem. Veja [Origens de navegador](../integration/01-websocket-server.pt-br.md#origens-de-navegador) para
o porquê de isso não ser opcional.

Num proxy de produção no mesmo host servindo `https://ai.yourcompany.com`, mantenha o backend em loopback:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> O servidor impõe a lista exata de origens de navegador permitidas, mas não fornece autenticação de usuário, autorização nem
> TLS. Qualquer cliente permitido que alcance o socket pode conduzir sessões com as credenciais compartilhadas do processo. Coloque
> implantações não locais atrás de um proxy reverso que forneça TLS e autenticação.

## Configurar um proxy de produção

Este exemplo de nginx supõe que o certificado, o arquivo de senhas e o build do frontend já existam nos caminhos mostrados. Troque
o domínio e os caminhos pelos valores da sua implantação. Sirva a página pela mesma origem permitida acima; o navegador
conecta em `wss://ai.yourcompany.com/ws`.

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

## Conectar pelo JavaScript

Rode isto numa página servida da origem permitida. Cada chamada cria uma sessão nova, a menos que você passe um nome salvo. Ela
trata uma requisição em primeiro plano por conexão; mantenha um consumidor de eventos duradouro em sessões que agendam ou delegam
trabalho em segundo plano. Fechar um socket não é uma requisição de cancelamento do protocolo.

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

## Executar comandos de sessão

Numa conexão estabelecida, envie o nome simples do comando, sem `/`. Numa sessão estabelecida como `dev-session`:

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

Espere um `status` com `data` para concluir um comando como `info`; comandos em geral não emitem `cost`. Uma
turno de mensagem termina com `cost`, depois de um `error` se tiver falhado; uma mensagem recusada antes do turno recebe
só `error`. `request_id` aparece nas confirmações, em alguns erros e no quadro `cost` que termina o seu turno, mas não em
eventos `assistant` ou `status` de comando. Acompanhe uma operação pendente por conexão e não presuma que todo erro tem um
ID de correlação.

## Enviar referências de mídia

A confirmação de `session` anuncia `message_attachments_v1`. Envie a mídia pelo seu próprio backend antes de mandar
uma única `message` atômica com texto e referências a anexos; este servidor não tem endpoint de envio. A raiz de mídia é
`OCTOMIND_MEDIA_ROOT` (padrão `/home/octo/.octomind/media`), independente de `OCTOMIND_DATA_DIR`.

Para testar com uma imagem local, use um `screenshot.png` existente (no máximo 5 MiB). Pare o servidor anterior e reinicie-o com
a mesma raiz de mídia:

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

Depois de estabelecer `dev-session`, envie este frame, trocando `size` pela contagem de bytes do arquivo:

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

O ID precisa ter exatamente 24 letras/dígitos ASCII e corresponder exatamente a um único arquivo regular, não symlink, chamado `ID.extension`. O
modelo precisa suportar visão para imagens ou vídeo para vídeos. Referências de áudio são verificadas quanto à legibilidade, mas não são
repassadas ao modelo. Veja o [contrato de anexos](../integration/01-websocket-server.pt-br.md#do-cliente-para-o-servidor) para os
detalhes completos do payload.

## Operar várias sessões

Use conexões separadas para trabalho em primeiro plano simultâneo, porque uma conexão trata uma requisição por vez. O
auxiliar acima abre uma conexão por chamada e omite o nome da sessão para obter sessões distintas:

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

Entre conexões, uma mensagem ou comando que encontre a sessão bloqueada retorna um erro de ocupado. Espere a conclusão antes de
outra operação na mesma sessão. Desconectar não apaga o histórico; passe um `sessionId` retornado como terceiro
argumento do auxiliar para retomá-la. IDs de sessão não são fronteiras de autorização de usuário: todos os clientes compartilham as credenciais do
processo do servidor, o acesso ao sistema de arquivos e as ferramentas configuradas.

## Perguntas comuns

- **Por que o handshake do navegador retorna 403?** Permita a origem exata da página, com esquema e porta. Clientes
  nativos sem cabeçalho `Origin` ignoram essa verificação; uma lista permitida não os autentica.
- **Por que um ack chegou antes de uma falha?** Ack significa que uma entrada interpretada e validada foi recebida, não que a sessão
  dela existe, que obteve um lock ou que a execução deu certo. JSON inválido ou erros de validação semântica não recebem ack.
- **Por que uma resposta está incompleta?** Trate `error`, fechamento antecipado do socket e um timeout do cliente. Um evento
  `assistant` contém um bloco da resposta, não necessariamente um token. Continue lendo eventos em sessões que rodam trabalho
  em segundo plano.
- **Por que um payload grande desconectou?** Os limites de frame/mensagem e a validação de conteúdo usam 10 MiB. O envelope
  serializado conta para o limite de transporte; frames grandes demais podem fechar a conexão sem erro de aplicação.

## Mensagens do protocolo

| Direção | Tipo | Finalidade |
|-----------|------|---------|
| Cliente -> Servidor | `session` | Cria ou retoma uma sessão (sem chamada de IA). Sem `session_id`, o servidor cria uma sessão com nome automático; com `session_id`, retoma a sessão se existir em disco, senão cria uma com esse nome. O `resume` opcional (`stream`, `after`) reproduz a saída que uma conexão caída perdeu e assume a saída da sessão. |
| Cliente -> Servidor | `message` | Envia entrada do usuário (campo `content`, máx. 10 MiB; `attachments` opcional) |
| Cliente -> Servidor | `command` | Executa um comando de sessão (campo `command`, nome simples sem a `/` inicial; array `args` opcional) |
| Servidor -> Cliente | `ack` | Confirmação de recebimento quando uma entrada de cliente interpretada e validada é lida (`message_type`, `request_id` opcional, `session_id` opcional, `status = "received"`; acks de sessão também anunciam `capabilities` e, uma vez vinculados, o `stream` e o `stream_seq`, além de `resumed` quando foi pedida retomada). Entrada malformada/inválida retorna `error`. |
| Servidor -> Cliente | `assistant` | Texto da resposta da IA (`content`) |
| Servidor -> Cliente | `thinking` | Pensamento estendido (`content`, se o modelo suportar) |
| Servidor -> Cliente | `tool_use` | Ferramenta sendo chamada (`tool`, `tool_id`, `server`, `params`) |
| Servidor -> Cliente | `tool_result` | Resultado da execução da ferramenta (`tool`, `tool_id`, `server`, `content`, `success`) |
| Servidor -> Cliente | `cost` | Uso/custo acumulado da sessão; termina um turno de mensagem (também um que falhou ou foi cancelado) e cada turno que a sessão inicia sozinha |
| Servidor -> Cliente | `status` | Texto de status livre em `message` (por exemplo, as boas-vindas da conexão, `Session created: <id>` / `Session resumed: <id>`, avisos de comando executado, `Session ended`, `Conversation compressed`). Status de conclusão de comando levam `data`; turnos de mensagem terminam com `cost`. Pode levar um `session_id` opcional. |
| Servidor -> Cliente | `error` | Texto de erro em `message`, com `request_id` em alguns caminhos de falha; não é garantido |
| Servidor -> Cliente | `mcp_notification` | Notificação repassada de um servidor MCP (`server`, `method`, `params`, `tool_id` opcional) |
| Servidor -> Cliente | `skill` | Evento do ciclo de vida de skill (`action` = activate/use/forget, `name`, `trigger` opcional) |
| Servidor -> Cliente | `evolution` | Evento do ciclo de vida de comportamento fundamentado (`action`, `id`, `name`, `kind`, `state`, `scope`); definido, mas hoje não é enviado |
| Servidor -> Cliente | `injected` | Entrada do inbox sendo adicionada à conversa (`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`); emitida logo antes de a IA responder para a interface mostrar o que a disparou |

Todo frame que uma sessão produz também leva `stream_seq` (1, 2, 3 … por stream), então um painel que reconecta pode
vincular com `resume` e renderizar só o que perdeu.

Para os campos completos, veja a [referência do WebSocket](../integration/01-websocket-server.pt-br.md).

## Veja também

- [Referência do servidor WebSocket](../integration/01-websocket-server.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Webhooks orientados a eventos](02-event-driven-agent.pt-br.md)
