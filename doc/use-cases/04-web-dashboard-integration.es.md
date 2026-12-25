# Integración con un panel web: incrustar un agente de IA por WebSocket

Usa esta guía para conectar un panel en el navegador con el servidor WebSocket de Octomind e incrustar un agente de IA en tu frontend web.
Cubre la preparación de la sesión, la finalización de peticiones, las referencias a medios y los límites de despliegue para desarrolladores de frontend.

## Arrancar el servidor

Ejecútalo desde el checkout sobre el que deba trabajar el asistente, con las credenciales del proveedor configuradas.

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` es por defecto `127.0.0.1` y `--port` (corto `-p`) `8080`, así que `octomind server` sin más se enlaza a
`ws://127.0.0.1:8080`. El posicional opcional `TAG` elige un agente de tap como `assistant` o
`developer`; omítelo para usar el `default` raíz. Un nombre simple solo se resuelve si está definido explícitamente en los
`[[roles]]` locales; los roles locales desconocidos y los agentes de tap ausentes fallan al resolverse o al inicializar la sesión.

```bash
octomind server -p 8080
```

Como el panel conecta desde un navegador, debes permitir el origen de la página: el servidor rechaza cualquier handshake
con una cabecera `Origin` no listada:

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

Pasa `--allow-origin` una vez por origen. Consulta [Orígenes de navegador](../integration/01-websocket-server.es.md#orígenes-de-navegador) para
saber por qué no es opcional.

Para un proxy de producción en la misma máquina que sirva `https://ai.yourcompany.com`, mantén el backend en loopback:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> El servidor impone la lista exacta de orígenes de navegador, pero no ofrece autenticación de usuarios, autorización ni
> TLS. Cualquier cliente permitido que llegue al socket puede manejar sesiones con las credenciales compartidas del proceso. Pon
> los despliegues no locales detrás de un proxy inverso que aporte TLS y autenticación.

## Configurar un proxy de producción

Este ejemplo de nginx supone que tu certificado, archivo de contraseñas y compilación del frontend ya existen en las rutas mostradas. Sustituye
el dominio y las rutas por los de tu despliegue. Sirve la página desde el mismo origen permitido arriba; el navegador
conecta a `wss://ai.yourcompany.com/ws`.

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

## Conectar desde JavaScript

Ejecuta esto en una página servida desde el origen permitido. Cada llamada crea una sesión nueva salvo que pases un nombre guardado. Gestiona
una petición en primer plano por conexión; mantén un consumidor de eventos de larga duración en las sesiones que programen o deleguen
trabajo en segundo plano. Cerrar un socket no es una petición de cancelación del protocolo.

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

## Ejecutar comandos de sesión

En una conexión establecida, envía el nombre del comando sin `/`. Para una sesión establecida como `dev-session`:

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

Para dar por terminado un comando como `info`, espera un `status` con `data`; los comandos en general no emiten `cost`. Un
turno de mensaje termina con `cost`, precedido de un `error` si falló; un mensaje rechazado antes de su turno solo recibe `error`.
`request_id` aparece en las confirmaciones, en algunos errores y en la trama `cost` que cierra tu turno, pero no en los eventos
`assistant` ni en los `status` de comandos. Lleva una sola operación pendiente por conexión y no supongas que todo error tiene ID
de correlación.

## Enviar referencias a medios

La confirmación de `session` anuncia `message_attachments_v1`. Sube los medios con tu propio backend antes de enviar
un `message` atómico con texto y referencias de adjuntos; este servidor no tiene endpoint de subida. La raíz de medios es
`OCTOMIND_MEDIA_ROOT` (por defecto `/home/octo/.octomind/media`), independiente de `OCTOMIND_DATA_DIR`.

Para probar con una imagen local, usa un `screenshot.png` existente (como máximo 5 MiB). Detén el servidor anterior y reinícialo con
la misma raíz de medios:

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

Tras establecer `dev-session`, envía esta trama sustituyendo `size` por el número de bytes del archivo:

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

El ID debe tener exactamente 24 letras o dígitos ASCII y coincidir exactamente con un archivo normal, no symlink, llamado `ID.extension`. El
modelo debe admitir visión para imágenes o vídeo para vídeos. En las referencias de audio se comprueba que se puedan leer, pero no se
reenvían al modelo. Consulta el [contrato de adjuntos](../integration/01-websocket-server.es.md#del-cliente-al-servidor) para los detalles completos de la carga.

## Manejar varias sesiones

Usa conexiones separadas para el trabajo simultáneo en primer plano, porque una conexión atiende una petición cada vez. El
ayudante de arriba abre una conexión por llamada y omite el nombre de sesión para obtener sesiones distintas:

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

Entre conexiones, un mensaje o comando que encuentre su sesión bloqueada devuelve un error de ocupado. Espera a que termine antes de
otra operación en la misma sesión. Desconectar no borra el historial; pasa un `sessionId` devuelto como tercer
argumento del ayudante para reanudarla. Los ID de sesión no son límites de autorización de usuarios: todos los clientes comparten las
credenciales, el acceso al sistema de archivos y las herramientas configuradas del proceso del servidor.

## Preguntas frecuentes

- **¿Por qué el handshake del navegador devuelve 403?** Permite el origen exacto de la página, con esquema y puerto. Los clientes
  nativos sin cabecera `Origin` saltan esta comprobación; una lista de permitidos no los autentica.
- **¿Por qué llegó un ack antes de un fallo?** El ack significa que se recibió una entrada analizada y validada, no que su sesión
  exista, que haya obtenido un cerrojo o que la ejecución haya ido bien. Un JSON no válido o errores de validación semántica no reciben ack.
- **¿Por qué una respuesta está incompleta?** Gestiona `error`, el cierre anticipado del socket y un tiempo de espera del cliente. Un evento `assistant`
  contiene un bloque de la respuesta, no necesariamente un token. Sigue leyendo eventos en las sesiones que ejecutan trabajo en segundo plano.
- **¿Por qué una carga grande desconectó?** Los límites de trama y mensaje y la validación de contenido usan 10 MiB. El sobre
  serializado cuenta para el límite de transporte; las tramas demasiado grandes pueden cerrar la conexión sin error de aplicación.

## Mensajes del protocolo

| Dirección | Tipo | Propósito |
|-----------|------|---------|
| Cliente -> Servidor | `session` | Crea o reanuda una sesión (sin llamada a la IA). Sin `session_id` el servidor crea una con nombre automático; con `session_id` reanuda esa si existe en disco y si no crea una con ese nombre. El `resume` opcional (`stream`, `after`) reproduce la salida que se perdió una conexión caída y se queda con la salida de la sesión. |
| Cliente -> Servidor | `message` | Envía entrada del usuario (campo `content`, máx. 10 MiB; `attachments` opcional) |
| Cliente -> Servidor | `command` | Ejecuta un comando de sesión (campo `command`, nombre sin la `/` inicial; array `args` opcional) |
| Servidor -> Cliente | `ack` | Confirmación de recepción cuando se lee una entrada analizada y validada (`message_type`, `request_id` opcional, `session_id` opcional, `status = "received"`; los acks de sesión anuncian además `capabilities` y, una vez enlazada, el `stream` y su `stream_seq`, más `resumed` cuando se pidió reanudar). Una entrada mal formada o no válida devuelve `error`. |
| Servidor -> Cliente | `assistant` | Texto de respuesta de la IA (`content`) |
| Servidor -> Cliente | `thinking` | Razonamiento ampliado (`content`, si el modelo lo admite) |
| Servidor -> Cliente | `tool_use` | Herramienta que se llama (`tool`, `tool_id`, `server`, `params`) |
| Servidor -> Cliente | `tool_result` | Resultado de la herramienta (`tool`, `tool_id`, `server`, `content`, `success`) |
| Servidor -> Cliente | `cost` | Uso y costo acumulados de la sesión; cierra un turno de mensaje (también uno fallido o cancelado) y cada turno que la sesión inicia por sí misma |
| Servidor -> Cliente | `status` | Texto de estado libre en `message` (p. ej. la bienvenida de conexión, `Session created: <id>` / `Session resumed: <id>`, avisos de comando ejecutado, `Session ended`, `Conversation compressed`). Los estados de finalización de comandos llevan `data`; los turnos de mensaje terminan con `cost`. Puede llevar `session_id` opcional. |
| Servidor -> Cliente | `error` | Texto de error en `message`, con `request_id` en algunas rutas de fallo; no está garantizado |
| Servidor -> Cliente | `mcp_notification` | Notificación reenviada de un servidor MCP (`server`, `method`, `params`, `tool_id` opcional) |
| Servidor -> Cliente | `skill` | Evento del ciclo de vida de una habilidad (`action` = activate/use/forget, `name`, `trigger` opcional) |
| Servidor -> Cliente | `evolution` | Evento del ciclo de vida de un comportamiento fundamentado (`action`, `id`, `name`, `kind`, `state`, `scope`); definido, pero hoy no se envía |
| Servidor -> Cliente | `injected` | Entrada de la bandeja que se añade a la conversación (`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`); se emite justo antes de que responda la IA para que la interfaz muestre qué lo disparó |

Cada trama que produce una sesión lleva además `stream_seq` (1, 2, 3 … por flujo), así que un panel que se reconecta puede
enlazarse con `resume` y pintar solo lo que se perdió.

Para los campos en detalle, consulta la [referencia de WebSocket](../integration/01-websocket-server.es.md).

## Ver también

- [Referencia del servidor WebSocket](../integration/01-websocket-server.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Webhooks por eventos](02-event-driven-agent.es.md)
