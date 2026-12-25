# Roles y permisos de herramientas para agentes de IA

Configura roles para elegir prompts de sistema, ajustes de modelo y herramientas de un agente de IA, y para comprobar los permisos efectivos. Esta
guía es para quien crea roles locales, define concesiones de herramientas o inspecciona los permisos efectivos de un agente de tap.

## Cómo funcionan los roles

Cada sesión se ejecuta con un rol. El rol determina:

- **Prompt de sistema**: instrucciones para la IA
- **Acceso a servidores MCP**: qué servidores de herramientas hay disponibles
- **Permisos de herramientas**: qué herramientas concretas se pueden usar
- **Perfil de modelo**: anulaciones opcionales `[roles.model]` heredadas de `[model]`

> **Rol frente a agente de tap.** Un **rol** es una entrada simple `[[roles]]` de tu configuración, que se identifica por su nombre (p. ej.
> `helper`). Un **agente de tap** es un manifiesto listo publicado en un tap (un registro de agentes), que se identifica por su nombre
> (p. ej. `developer`). Un nombre sin rol coincidente en tu configuración se resuelve a través del registro,
> obteniendo el manifiesto y fusionándolo encima de tu configuración. Un rol de tu configuración con el mismo nombre que un agente de tap tiene prioridad sobre él. La etiqueta de un agente de tap es `<namespace>` (el agente base de un espacio de nombres, como `developer`) o `<namespace>:<variant>` (una variante de un tap privado, como `acme:reviewer`; una especialidad es una habilidad, ver [Habilidad o variante](../integration/04-tap-system.es.md#habilidad-o-variante)). Consulta [Sistema de taps](../integration/04-tap-system.es.md) para
> los detalles.

## Roles de la configuración frente a agentes de tap

Ayuda saber qué existe de fábrica. La configuración predeterminada trae tres roles simples y el tap predeterminado
(`muvon/tap`, que corresponde al repositorio de GitHub `github.com/muvon/octomind-tap`) aporta agentes de tap que se identifican por su nombre:

| Tipo | Identificador | Qué es |
|------|------------|------------|
| Rol de configuración | `task_refiner` | Afinado de consultas sin referencias explícitas a servidores |
| Rol de configuración | `task_researcher` | Ayudante de investigación que concede `view` explícitamente cuando `filesystem` se resuelve |
| Rol de configuración | `reduce` | Resumen y reducción sin referencias explícitas a servidores |
| Agente de tap | `assistant` | El `default` de la configuración; su prompt y herramientas salen del manifiesto resuelto |
| Agente de tap | `developer` | Agente de desarrollo de ejemplo; su prompt y herramientas salen del manifiesto resuelto |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

Pasa el nombre exacto del agente; los comodines no funcionan. Tras el arranque, comprueba qué herramientas tiene la sesión:

```text
/role
/mcp list
```

## Definir roles propios

Añade esta entrada de rol completa en `roles.toml` junto al `config.toml` generado. Usa `[[roles]]` con un `name`, no una
tabla con el nombre del rol. Elige un nombre simple único; consulta [Prioridad de roles](#prioridad-de-roles) para las colisiones.

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### Campos de un rol

`name`, `system` y `welcome` definen el rol. `[roles.model]` es opcional; cada campo que contiene hereda de
`[model]` si se omite.

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `name` | string | sí | Identificador del rol |
| `system` | string | sí | Prompt de sistema (admite [variables de plantilla](../reference/04-environment-variables.es.md#variables-de-plantilla)) |
| `welcome` | string | sí | Mensaje de bienvenida al empezar la sesión |
| `model` | table | no | Perfil de modelo parcial; lo omitido hereda de `[model]` |
| `mcp` | table | no | Si está, incluye `server_refs` y `allowed_tools`; si falta, ambos empiezan vacíos |

`[roles.model]` acepta todos los campos de la tabla principal `[model]`.

**Prioridad de resolución del modelo.** Cuando varias fuentes definen un modelo, Octomind usa la primera en este orden:

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

El `[roles.model]` de un rol puede sustituir cualquier parte del perfil completo. Los campos ausentes heredan por la cadena;
omitir el bloque usa el perfil heredado sin cambios. Para conocer en detalle la selección de modelos, consulta
[Proveedores](04-providers.es.md).

Para ejecutar varios pasos fuera de una sesión, consulta [Flujos de trabajo](09-workflows.es.md).

## Permisos de herramientas

### Referencias a servidores

`server_refs` lista las concesiones explícitas de servidores. Por ejemplo, sustituye la tabla MCP del rol `helper` por:

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

Un `server_refs` vacío quita las concesiones explícitas, pero los servidores con `auto_bind` de coincidencia exacta siguen uniéndose al rol. Las sesiones
interactivas de CLI reciben además `schedule` y `monitor` de `orchestration`, incluso cuando el rol no referencia ningún servidor. Ese
añadido interactivo no concede por sí mismo `tap`.

Una entrada de `server_refs` que nombre un servidor que no está en el registro global se **descarta en silencio** (solo produce un
registro de depuración: `referenced by role but not found in global registry`). Ver la nota sobre `filesystem` más abajo.

### Herramientas permitidas

`allowed_tools` controla las herramientas dentro de los servidores referenciados explícitamente. Esta tabla alternativa usa solo servidores declarados
en la plantilla predeterminada:

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

Consulta [Configuración](03-configuration.es.md#servidores-mcp) para los cuatro servidores integrados y sus grupos de herramientas.

`filesystem` no está declarado en el registro de servidores predeterminado. Apórtalo mediante tu configuración MCP externa o una capacidad
de tap antes de usar los ejemplos de abajo. Los nombres de herramientas pertenecen al esquema de ese servidor externo; inspecciónalos antes de
elegir un filtro:

```text
/mcp list
/mcp full
```

**Sintaxis de patrones:**

- `"server:*"`: todas las herramientas de un servidor
- `"server:prefix_*"`: coincidencia por prefijo dentro de un servidor (p. ej. `filesystem:sh*` coincide con `shell`)
- `"server:tool_name"`: una herramienta concreta
- `"tool_name"` (sin dos puntos): forma compatible hacia atrás; coincide con ese nombre en **todos** los servidores referenciados
- Array vacío `[]`: sin filtro de rol; el filtro `tools` de cada servidor registrado sigue aplicándose

Una lista de permitidos de rol no vacía sin
ningún patrón coincidente descarta un servidor referenciado explícitamente. El filtro de rol sustituye al filtro `tools` del servidor, así que
`server:*` expone todas sus herramientas aunque la entrada del registro tuviera un filtro más estrecho.

### Permisos efectivos

Un rol no recurre a una lista global de permitidos. Si incluyes `[roles.mcp]`, indica los dos campos:

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

Las concesiones de herramientas no son un sandbox del sistema operativo. El `monitor` interactivo puede ejecutar comandos; las herramientas de ejecución y la activación
automática de capacidades pueden añadir herramientas. Los ejecutables del proyecto en `.agents/tools/` se añaden además sin depender de las listas de rol
cuando la sesión tiene servidores MCP. Inspecciona `/mcp list` tras activar algo o cambiar de rol.

Para desactivar la activación automática de capacidades, edita esta clave raíz antes de todas las cabeceras de tabla:

```toml
auto_capabilities = false
```

Esto no quita las herramientas de sesión interactiva ni las locales del proyecto. Consulta [Herramientas MCP](07-mcp-tools.es.md) para la superficie
de herramientas en ejecución.

## Servidores con enlace automático

Los servidores MCP pueden adjuntarse solos a roles concretos. Por ejemplo, guarda esto como `mcp-core.toml` en el directorio de configuración para
sustituir la definición del servidor `core` y enlazarla al nombre exacto del agente:

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` coincide con el nombre del rol por cadena **exacta**.

El servidor enlazado se añade solo al `server_refs` del rol aunque no esté listado. Hay una segunda
mitad fácil de pasar por alto:

- En las referencias de servidor recién añadidas, si el rol usa un `allowed_tools` **restringido** (una lista no vacía), el enlace
  añade además `"<server>:*"` a `allowed_tools`, para que quienes consumen la configuración sean coherentes con el servidor añadido.
- Si `allowed_tools` está **vacío** (sin restricción), no hace falta parchear nada: todo lo del servidor enlazado ya
  está permitido.

Si el filtro de rol excluyó una referencia explícita, el enlace automático puede volver a añadir ese servidor. El filtro `tools` del propio servidor
sigue aplicándose a la definición enlazada. Inspecciona el resultado:

```bash
octomind run developer
```

```text
/mcp list
```

## Ejemplos de roles

Añade estas entradas a `roles.toml`. Suponen que registraste un servidor `filesystem` que expone `view` y
`text_edit`; usa la [configuración de servidor externo](03-configuration.es.md#servidores-mcp) con ese nombre de servidor y tu ejecutable
instalado. Muestran concesiones de servidores, no un sandbox completo.

### Acceso completo de desarrollo

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### Analista con concesión de view

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### Redactor de documentación

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## Usar roles propios

Tras añadir los ejemplos y configurar el servidor filesystem, arranca cada uno por su nombre local:

```bash
octomind run developer
octomind run analyst
octomind run docs
```

El ejemplo `docs` requiere una credencial de OpenAI. No hay rol simple `developer` en la configuración de fábrica; el ejemplo de
arriba lo crea, y un rol local gana a un agente de tap del mismo nombre. Sin ese rol, `octomind run developer`
arranca el agente de tap `developer`.

### Cambiar de rol a mitad de sesión

Estos nombres sin prefijo se refieren explícitamente a las entradas locales `[[roles]]` de los ejemplos anteriores:

```text
/role
/role analyst
```

Un cambio correcto con `/role` reconstruye el prompt de sistema, reinicializa MCP, aplica el perfil de modelo resuelto del nuevo
rol y guarda el rol en la sesión. No cambia la configuración global. La aplicación del perfil puede sustituir
una elección anterior de `/model` o `/effort`; vuelve a aplicar esos comandos tras cambiar si lo necesitas.

### Prioridad de roles

Dos casos distintos; no los mezcles:

1. **Choque de nombres entre manifiesto y configuración.** Cuando un manifiesto de tap contiene una entrada `[[roles]]` cuyo `name` duplica un
  rol ya definido en tu configuración base, **gana el rol base (de la configuración)** y el del manifiesto con el mismo nombre se
  omite (la fusión de manifiestos deduplica por nombre y gana la base).
2. **Un rol local con el mismo nombre que un agente de tap tiene prioridad.** `octomind run developer` arranca entonces tu rol local
  `developer`, no el agente de tap. Usa un nombre que ningún agente de tap tenga cuando quieras ambos.

> **Los nombres simples de rol desconocidos se rechazan.** Los nombres sin prefijo que das se validan antes de preparar la sesión o cambiar con `/role`,
> salvo que el nombre sea un agente de tap como `developer` (un rol local
> con el mismo nombre gana). Una etiqueta con `:` que ningún tap tenga falla con un error que lista las variantes de su espacio de nombres o dice que ningún tap instalado la tiene. Escribe exactamente los nombres de los roles locales.

## Solución de problemas

**¿Por qué falta una herramienta?** Comprueba que su servidor esté registrado, referenciado o enlazado, y que la lista de permitidos lo admita.
Después mira el estado de la conexión y los esquemas:

```text
/mcp health
/mcp full
```

**¿Por qué hay herramientas con `server_refs` vacío?** Revisa el enlace automático, el añadido interactivo de `schedule`/`monitor`,
las capacidades automáticas y las herramientas locales del proyecto. Unas concesiones explícitas vacías no describen toda la ejecución.

**¿Por qué editar un rol borra ajustes antiguos?** Cuando varios archivos de configuración definen un rol con el mismo nombre, la última
entrada sustituye entera a las anteriores. Repite sus campos obligatorios. Con los manifiestos de tap ocurre al revés: se conserva el rol o
servidor MCP que tu configuración ya tenga con el mismo nombre. Valida tras editar:

```bash
octomind config --validate
```

## Ver también

- [Configuración](03-configuration.es.md)
- [Proveedores de IA](04-providers.es.md)
- [Sesiones](05-sessions.es.md)
- [Herramientas MCP](07-mcp-tools.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
