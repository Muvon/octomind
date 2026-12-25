# Servidores MCP dinámicos: añade servidores MCP en ejecución

Usa la herramienta integrada `mcp` para conectar y gestionar servidores MCP en una sesión en vivo cuando necesites más herramientas a mitad de
tarea. Esta guía es para quien quiere decidir qué conexiones conservar para sesiones futuras.

## Primeros pasos

La herramienta `mcp` está en el servidor MCP integrado `runtime`. Tu rol debe incluir ese servidor y permitir `runtime:mcp` o
`runtime:*`. En el tap integrado, el agente `octomind` lo tiene; el agente predeterminado `assistant`, no.

```bash
octomind run octomind
```

Pide a la IA que inspeccione sus servidores antes de añadir uno:

```text
List your MCP servers and tell me which are enabled.
```

La IA llama a `mcp` con este objeto JSON de argumentos. Los ejemplos JSON de abajo son argumentos de herramientas, no comandos de shell
ni de barra.

```json
{
  "action": "list"
}
```

El resultado separa `Configured servers:` de `Dynamic servers:`. Las filas configuradas incluyen el tipo de servidor y una
etiqueta `active`; las dinámicas muestran si están activadas o desactivadas. Ambas incluyen el filtro de herramientas guardado y la marca de persistencia.
La etiqueta `active` configurada no es un sondeo de estado en vivo; usa `/mcp health` para diagnosticar conexiones. Los inventarios reales
dependen de tu rol, taps y configuración.

## Conectar un servidor

`add` registra un servidor sin conectar; `enable` conecta, descubre sus herramientas y las expone a la IA. Los registros
dinámicos pertenecen a la sesión actual.

### Servidores stdio (herramientas locales)

Con `octocode` instalado y disponible en el PATH del proceso de Octomind, pide:

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

Las llamadas `mcp` correspondientes son:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

Usa los argumentos de arranque de Octocode que muestra la plantilla de configuración predeterminada. No des por supuesto un número o conjunto fijo de
herramientas: usa los nombres que devuelva `enable` o mira `/mcp list`.

`timeout_seconds` es opcional y por defecto **30**. En las llamadas de herramientas es un plazo de inactividad que se reinicia con el progreso MCP.
Súbelo solo cuando un servidor no pueda informar progreso ni devolver una tarea para un trabajo largo y acotado.

### Servidores HTTP

Para un servidor MCP que ya tengas en `http://localhost:3000/mcp`, usa estos argumentos. Sustituye la URL por el
endpoint MCP real de tu servidor; una URL de API REST normal no sirve.

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

La herramienta dinámica no acepta `headers`, `env` ni `cwd`. Si el servidor necesita valores propios en esos campos, defínelo
en TOML. Por ejemplo, pon esto en un archivo `.toml` del directorio de configuración y reinicia con el rol correspondiente.
Aporta `MY_MCP_TOKEN` en el entorno antes de arrancar Octomind.

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` coincide exactamente con el nombre completo del rol. Consulta la [Referencia de
configuración](../reference/03-config-reference.es.md) para la configuración estática de servidores.

### Filtrado de herramientas

Pasa el filtro deseado a `enable` usando nombres reales del inventario del servidor. Por ejemplo, si el servidor informa
`semantic_search`, esto expone solo esa herramienta:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

Un `*` final coincide con un prefijo de nombre; `tools: []` expone todo el inventario. Cada `enable` añade a las herramientas ya
expuestas, así que para reducir el conjunto haz antes `disable` del servidor:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

La ruta actual de conexión dinámica aplica el filtro dado a `enable`. Un valor `tools` dado a `add` se guarda
en la configuración del servidor, pero el `enable` dinámico no lo aplica por sí solo. Además, el filtro de `enable` no se escribe
de vuelta en esa configuración: `persist` guarda la configuración registrada, no el filtro temporal. Para una
restricción persistente, incluye `tools` al registrar el servidor y pasa el mismo filtro a `enable`. Por
ejemplo, usa este `add` en lugar del sin restricción de arriba:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

Verifica el inventario de la siguiente sesión tras conservarlo.

## Conservar o desconectar un servidor

Si un servidor resulta útil, consérvalo:

```json
{
  "action": "persist",
  "name": "octocode"
}
```

Esto escribe `mcp-octocode.toml` en el directorio de configuración de Octomind. También funciona con servidores cargados de la configuración.

| Estado al conservar | `auto_bind` guardado |
|---|---|
| Activado, con un rol actual | El nombre exacto del rol actual |
| Desactivado | Vaciado; el `server_refs` explícito de un rol aún puede seleccionar el servidor |

El directorio de configuración es `~/.local/share/octomind/config` en macOS/Linux y `%LOCALAPPDATA%/octomind/config` en Windows.
Si `OCTOMIND_DATA_DIR` está definido, es `$OCTOMIND_DATA_DIR/config`. `persist` siempre escribe ahí, incluso cuando
`OCTOMIND_CONFIG_PATH` hace que el arranque cargue otro directorio. Usa el directorio de datos normal al probar la persistencia:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

Los archivos `mcp-*.toml` conservados se cargan después de los normales y sustituyen servidores del mismo nombre. Desactivar un servidor solo
afecta a la superficie de herramientas en vivo; no reescribe la configuración guardada:

```json
{
  "action": "disable",
  "name": "octocode"
}
```

Para dejar de usar el servidor y quitar la anulación guardada, llama a estas por separado:

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` borra solo `mcp-octocode.toml`; no desconecta el servidor vivo ni quita declaraciones de otros
archivos. `remove` da de baja una entrada dinámica y limpia su proceso, pero no borra TOML guardado.

## Preguntas frecuentes

**¿Por qué no puedo escribir `/mcp add`?** La herramienta `mcp` gestiona servidores. El comando humano `/mcp` los inspecciona y solo admite
`info` (por defecto), `list`, `full`, `health`, `dump` y `validate`:

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**¿Por qué falló al activar o no expuso herramientas?** Comprueba el ejecutable y los argumentos en stdio, o el endpoint MCP real y la
autenticación en HTTP. Usa `/mcp health` y `/mcp full`, y compara las cadenas del filtro con los nombres devueltos. Si
falta `mcp`, revisa que `server_refs` y `allowed_tools` del rol den acceso a `runtime`. Un agente de tap necesita la
capacidad `runtime`.

**¿Por qué volvió el servidor en la siguiente sesión?** `disable` y `remove` no cambian la configuración guardada. Quita la
anulación conservada con `unpersist` y busca otras declaraciones o referencias explícitas en roles.

## Referencia de gestión de MCP

| Acción | Argumentos además de `action` | Efecto |
|---|---|---|
| `list` | Ninguno | Muestra servidores configurados y dinámicos con su estado |
| `add` | `name`, `server_type`; `command` en stdio, `url` en HTTP | Registra sin conectar; opcionales `args`, `tools`, `timeout_seconds` |
| `enable` | `name`, `tools` opcional | Conecta y activa las herramientas descubiertas con el filtro dado |
| `disable` | `name` | Desactiva las herramientas conservando el registro |
| `remove` | `name` | Quita un registro dinámico; no edita archivos de configuración |
| `persist` | `name` | Guarda la configuración registrada, definiendo o vaciando `auto_bind` |
| `unpersist` | `name` | Borra la anulación `mcp-<name>.toml` correspondiente |

Para crear agentes durante una sesión, usa `tap` con `action="create"`; consulta
[Delegación multiagente](05-multi-agent-delegation.es.md) para prepararlos y ejecutarlos.

Implementación: [gestión de servidores en ejecución](../../src/mcp/runtime/dynamic.rs), [inventario y filtrado
de herramientas](../../src/mcp/server.rs) y [selección por rol y servidor](../../src/config/mcp.rs).

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Delegación multiagente](05-multi-agent-delegation.es.md)
