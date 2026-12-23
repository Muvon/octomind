# Integración con editores: Neovim, Zed y JetBrains por ACP

Usa esta guía para conectar un editor o cliente compatible con ACP, como Neovim, Zed o JetBrains, con Octomind como agente de
programación. Cubre el comando de arranque, la preparación de la sesión, la inyección de MCP, el contenido de prompt admitido y la solución de problemas.

## Primeros pasos

| Editor | Cómo lanza agentes ACP | Sección |
|--------|----------------------------|---------|
| Neovim | Subproceso configurado por plugin | [Neovim](#neovim) |
| Zed | Agente ACP externo nativo | [Zed](#zed) |
| IDEs de JetBrains | Agente ACP externo de AI Assistant | [IDEs de JetBrains](#ides-de-jetbrains) |

Octomind funciona como agente ACP por stdio con JSON-RPC:

```bash
octomind acp assistant
```

Configura tu cliente con el ejecutable `octomind` y los argumentos `acp`, `assistant`. El editor lo lanza como
subproceso y se comunica por JSON-RPC en stdio. El rastreo ACP normal va a archivos en el subdirectorio `logs/` del directorio de datos.
Reserva stdout para JSON-RPC; comprueba el estado de salida del proceso y stderr para fallos anteriores a que se inicialice el registro
de ACP.

El rol o etiqueta posicional es opcional. Si se omite, el agente usa el rol predeterminado de tu configuración (de fábrica
`assistant`). `TAG` puede ser:

- Un **nombre de rol local** de tu configuración, o
- Un **agente de tap**, identificado por su etiqueta: `<namespace>` para el agente base de un espacio de nombres (p. ej. `developer`) o `<namespace>:<variant>` para una variante de un tap privado (p. ej. `acme:reviewer`).

Un rol local con el mismo nombre que un agente de tap tiene prioridad. `<namespace>:default` es el agente base `<namespace>`.

Para un rol de tap, lanza:

```bash
octomind acp developer
```

Omitir la etiqueta usa el `default` de la configuración, que es `assistant`. Los nombres de agentes de tap
deben resolverse a partir de manifiestos instalados u obtenidos. El tap predeterminado integrado es `muvon/tap`.

Cada sesión ACP lanza además un monitor de bandeja en segundo plano. Procesa las programaciones, monitores, ejecuciones de tap,
trabajos desacoplados, habilidades, avisos de salvaguardas y resultados de agentes en segundo plano encolados internamente sin esperar a un prompt del usuario; llegan
al editor como fragmentos de mensaje del lado del usuario. ACP no arranca los escuchadores de `octomind send` ni de webhooks propios de
`octomind run`.

## Configurar el comando de arranque

| Opción | Descripción |
|------|-------------|
| `TAG` | Nombre de agente (p. ej. `developer`) o de rol local. Omítelo para el valor predeterminado de la configuración. |
| `--readonly` | Ofrece y ejecuta solo herramientas con anotación MCP `readOnlyHint` verdadera. Una sin indicación cuenta como modificadora, así que la sesión no tiene shell ni puede delegar. El modo es fijo en la sesión y se restaura al reanudar. Restringe las herramientas que puede llamar el modelo; los scripts que configuraste (scripts `validate` de habilidades, scripts de salvaguardas, hooks) siguen ejecutándose. |
| `--name`, `-n` | Nombre de sesión preferido para la siguiente petición `new_session` |
| `--resume`, `-r` | Reanuda una sesión concreta por nombre en el siguiente `new_session` |
| `--resume-recent` | Reanuda la sesión más reciente del directorio de trabajo actual |
| `--model`, `-m` | Sustituye el nombre del modelo de las sesiones que arranque este agente (ejecución > rol > tap > `[model]` principal) |
| `--sandbox` | Aplica el sandbox de la plataforma con el directorio de arranque; ver la referencia de configuración |

Para una sesión con nombre o un destino de reanudación, pasa las opciones correspondientes en la lista de argumentos de tu editor:

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

Para sustituir el modelo o pedir sandbox:

```bash
octomind acp assistant --model octohub:auto --sandbox
```

La primera petición `session/new` consume `--name`, `--resume` y `--resume-recent`. Las opciones de modelo se aplican a
las sesiones creadas o cargadas durante la vida del proceso ACP. Arranca el proceso en el directorio del proyecto;
`session/new` aporta además un directorio de trabajo de sesión.

Los formatos de configuración de plugins de editor no están implementados en este repositorio. En la configuración de agente externo de tu cliente, usa
el ejecutable y la lista de argumentos de arriba; los ejemplos de protocolo de abajo definen el lado de Octomind de la conexión.

## Neovim

> Los fragmentos del lado del editor de abajo son ilustrativos. Las formas de configuración de los plugins cambian con el tiempo; confírmalas en la documentación actual de cada uno.

### CodeCompanion.nvim

CodeCompanion no trae un adaptador `octomind` integrado, así que configuras Octomind como adaptador ACP propio. Ajústalo a la versión de CodeCompanion que tengas instalada.

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

Para elegir otro agente de tap, sustituye `assistant` por su nombre, como
`developer`; `{ "acp" }` usa el valor predeterminado de la configuración, `assistant`.

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed admite ACP de forma nativa y configura los agentes ACP externos bajo `agent_servers`; una entrada de agente propio lleva
`"type": "custom"` más `command`, `args` y `env`. Añade a tu `settings.json` de Zed:

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

Sustituye `assistant` por otro nombre de agente como `developer`, o quita el segundo argumento para usar el valor predeterminado configurado.
Consulta la documentación de agentes externos de Zed para el esquema autoritativo.

## IDEs de JetBrains

Se admite mediante el plugin AI Assistant. Configura un agente ACP externo:

1. Abre **Settings > Tools > AI Assistant**
2. Añade un agente externo
3. Define el comando: `octomind acp assistant` (sustituye `assistant` por otro agente como `developer`, u omítelo para
   el valor predeterminado)

Consulta la documentación de agentes externos de JetBrains AI Assistant para el esquema autoritativo.

## Crear y reanudar sesiones

Un cliente ACP inicializa la conexión y crea una sesión. Estas peticiones JSON-RPC se envían en líneas separadas;
espera cada respuesta antes de enviar la siguiente. Sustituye `/absolute/project` por la ruta real de tu proyecto:

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

Usa el `sessionId` devuelto en las peticiones siguientes; en los ejemplos de abajo, `session-id-from-new` representa ese valor:

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

El agente anuncia compatibilidad con `loadSession`. Un cliente puede restaurar directamente un ID guardado:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## Inyección de servidores MCP

Los editores pueden inyectar servidores MCP adicionales en la sesión de Octomind mediante las peticiones ACP `session/new` y `session/load`.
Comportamiento:

- **Ámbito por sesión**: los servidores inyectados se fusionan en una instantánea de configuración por sesión y se añaden al
  `server_refs` del rol solo en esa sesión. Tu configuración base no se modifica.
- **Transportes admitidos**: solo `stdio` y `HTTP`. El agente anuncia compatibilidad HTTP MCP (`mcp_capabilities.http =
  true`) al inicializar, así que los clientes ofrecen servidores HTTP.
- **Transportes no admitidos**: `SSE` y cualquier transporte desconocido se omiten (se registran, no se conectan).
- **Tiempo de espera**: los servidores inyectados usan 30 segundos por operación; el progreso de la herramienta reinicia el plazo de inactividad, con un tope
  absoluto de 20 veces ese valor.
- **Credenciales**: el convertidor actual copia comando y args de stdio y nombre y URL de HTTP, pero ignora las entradas `env` de stdio
  y las `headers` HTTP de ACP. Configura las credenciales en la configuración de Octomind o en el entorno del proceso padre.
- **Choques de nombres**: gana un servidor existente en la configuración; la inyección no sustituye uno del mismo nombre. Los filtros de rol siguen
  aplicándose, así que añadir una referencia a un servidor no garantiza que sus herramientas sean visibles.

Para un servidor HTTP local que ya escucha en el puerto 3000:

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

Inspecciona las herramientas resultantes con `/mcp full`. Consulta [Herramientas MCP](07-mcp-tools.es.md) para ejemplos de servidores TOML autenticados.

## Adjuntar archivos, imágenes y vídeo

ACP acepta bloques de texto, recursos de texto incrustados (archivos mencionados con @), enlaces a archivos locales, imágenes base64 en línea y
recursos blob incrustados cuyo tipo MIME empiece por `video/`. Se adjuntan todas las imágenes y vídeos de un prompt.
El audio y otros recursos blob siguen sin admitirse.

El texto incrustado se incluye como un bloque delimitado etiquetado con su URI, en orden con el texto del prompt que lo rodea:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

Un enlace a recurso se lee como texto UTF-8 solo si su ruta resuelta está dentro del directorio de trabajo de la sesión:

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

Los enlaces fuera de ese directorio (incluidos escapes por symlink), los enlaces remotos, los archivos ausentes, los directorios y el UTF-8 no válido
producen una nota breve en el prompt. Octomind no obtiene enlaces a recursos remotos. El texto incrustado y el enlazado comparten el
tope de tokens por prompt que reciben los resultados de herramientas, `mcp_response_tokens_threshold` (por defecto `20000`). El texto que lo supere se corta con
un aviso.

Como ejemplo concreto de imagen, este prompt JSON-RPC adjunta un PNG de un píxel:

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

Para vídeo, construye un bloque de recurso con los bytes base64 de tu archivo:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

Sustituye `BASE64_VIDEO_BYTES` por los datos de vídeo codificados y coloca el bloque en `session/prompt.params.prompt` junto al
texto. La URI etiqueta el recurso; el manejador consume `blob`. El modelo elegido debe admitir el medio que envías.

## Comandos de barra disponibles

El agente ACP anuncia actualmente **26 nombres de comandos** durante la sesión. Los nombres se envían **sin la `/` inicial**:
el cliente la antepone al mostrarlos:

`help`, `role`, `model`, `done`, `info`, `clear`, `copy`, `context`, `list`, `session`, `run`, `workflow`, `mcp`,
`plan`, `prompt`, `image`, `video`, `loglevel`, `report`, `skill`, `effort`, `schedule`, `agents`, `usage`, `login`,
`exit`

Notas:

- El menú omite algunos comandos registrados e incluye dos nombres no admitidos. Comandos como
  `/share`, `/analyze`, `/rename`, `/reply` y `/status` no se anuncian por ACP. `/reply` sigue funcionando si se escribe,
  pero devuelve la cita como texto JSON en vez de rellenar la entrada del editor.
- `/done` se trata de forma especial en ACP: comprime la conversación e informa el resultado. Si pasas instrucciones
  al final (`/done <instructions>`), el agente comprime primero, envía el estado de compresión y después procesa las
  instrucciones como un prompt normal.
- Dos nombres anunciados no están conectados al despachador compartido: `session` y `agents`. ACP los informa
  como no admitidos si se invocan. Usa `session/new`/`session/load` de ACP para gestionar sesiones desde el cliente y `/status agents`
  para la actividad.
- `/workflow` ejecuta flujos de tap por nombre: `/workflow` solo los lista, `/workflow <name>` muestra una definición sin
  ejecutarla y `/workflow <name> <input>` la ejecuta y devuelve su salida y costo al terminar. Los archivos de flujo
  en disco siguen ejecutándose con la CLI `octomind workflow`.
- `/effort` acepta `low`, `medium`, `high`, `xhigh` o `max` (la pista anunciada solo muestra los tres primeros).
- Los editores que admiten entrada de barra libre pueden enviar otros comandos registrados aunque no estén en el menú;
  los comandos desconocidos reciben una respuesta de comando no admitido en lugar de llegar al modelo.

Para clientes que aceptan entrada de barra libre:

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

La descripción anunciada de `/done` menciona un auto-commit, pero su manejador comprime la conversación (y, con un plugin que aprende de las sesiones, inicia la extracción de lecciones); no
hace commit de cambios. `/done` con instrucciones al final es propio de la ruta de prompts.

### Ejecución de comandos por programa

Más allá del menú de comandos, los clientes pueden invocar comandos por programa con el método de extensión ACP
`_octomind/command`. La petición lleva `{ session_id, command, args }`
y la respuesta devuelve `{ success, output, error }` con salida JSON estructurada. El valor de `command` debe incluir su
barra inicial:

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

Inspecciona `output.command_type` y sus datos específicos, además del `success` exterior: un comando atendido puede devolver
un error en su salida estructurada. El método de extensión no aplica el comportamiento de seguimiento de `/done <instructions>`
de la ruta de prompts.

## Informe de costo y uso

Mientras corre una sesión, el agente emite una notificación `SessionInfoUpdate` con una carga `_meta["octomind.usage"]` sobre
la notificación de sesión con `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`,
`cache_write_tokens` y `reasoning_tokens`. Los clientes que pasan `_meta` pueden mostrar el costo y uso de tokens en vivo.
El bloque de uso tiene esta forma (valores ilustrativos):

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## Selección de herramientas por rol

El rol elegido controla los servidores MCP y filtros de herramientas pedidos; es configuración, no una frontera de
seguridad por sí sola. Define roles locales con `[[roles]]` y valores `name` exactos. Consulta [Roles](06-roles.es.md) para la configuración y
la [Referencia de configuración](../reference/03-config-reference.es.md#ajustes-de-primer-nivel) para las restricciones del proceso.

## Solución de problemas

**Agente no encontrado:** asegúrate de que el editor encuentra el ejecutable y de que el rol pedido se resuelve. Comprueba la
disponibilidad de la CLI:

```bash
command -v octomind
octomind acp --help
```

**Sin respuesta o bloqueado:**

- Con el perfil de fábrica `octohub:auto`, ejecuta `octomind login`; con un modelo de proveedor directo, asegúrate de que su variable de
  credencial llegue al proceso del editor
- Puede que el editor necesite heredar variables de entorno del shell
- Mira `~/.local/share/octomind/logs/acp-debug.log` en busca de errores de ejecución

**Herramientas no disponibles:**

- Verifica que el rol tenga los `server_refs` y `allowed_tools` correctos
- Mira `~/.local/share/octomind/logs/acp-errors.jsonl` para detalles estructurados

**El agente no arranca:**

- Los fallos de inicialización del rastreo y del sumidero de errores de ACP usan `acp-init-errors.log`. Los fallos anteriores de configuración o rol pueden llegar
  a stderr; captura el estado de salida y stderr del hijo en tu cliente.

Las rutas de arriba son las predeterminadas de macOS/Linux. Windows usa `%LOCALAPPDATA%/octomind/logs/`; `OCTOMIND_DATA_DIR` mueve
todo el árbol de datos. Para un shell con la ubicación predeterminada:

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**¿Por qué una petición espera mientras se procesa un resultado en segundo plano?** Los prompts, comandos de extensión y trabajo de bandeja comparten
cerrojos de exclusión por sesión. En una sesión se ejecutan en serie.

## Referencia del código

- [Opciones de arranque](../../src/commands/acp.rs)
- [Sesiones, contenido de prompts, menú e inyección MCP](../../src/acp/agent.rs)
- [Extensión de comandos](../../src/acp/commands.rs)
- [Inicialización del registro](../../src/acp/mod.rs)
- [Rutas de datos](../../src/directories.rs)

## Ver también

- [Protocolo ACP](../integration/02-acp-protocol.es.md): handshake completo, capacidades y ciclo de vida de sesiones
- [Servidor WebSocket](../integration/01-websocket-server.es.md): transporte de integración alternativo
- [Referencia de la CLI](../reference/01-cli-reference.es.md): referencia completa de comandos y opciones de `octomind`
- [Comandos de sesión](../reference/02-session-commands.es.md): todos los comandos interactivos de sesión
