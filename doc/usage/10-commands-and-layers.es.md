# Comandos propios, agentes y plantillas de prompt

Añade a Octomind comandos propios, subagentes ACP y plantillas de prompt: defínelos en un archivo TOML de tu directorio de configuración.

## Primeros pasos

El comando `reduce` incluido comprime el historial de la conversación mediante el rol local `reduce`. En una sesión existente:

```text
/run
/run reduce
```

En Unix puedes [recargar la configuración](03-configuration.es.md#recargar-un-proceso-en-marcha-unix) para cargar comandos que apunten a
roles existentes. Si el cambio añade una entrada `[[roles]]`, como `analysis` abajo, se rechaza la recarga entera; reinicia
Octomind. Un arranque nuevo es así:

```bash
octomind run assistant
```

Consulta la [Referencia de configuración](../reference/03-config-reference.es.md) para las ubicaciones y reglas de carga.

## Tipos de extensión

- **Comandos**: pasos respaldados por ACP que se lanzan de forma interactiva con `/run <name>` (`[[commands]]`).
- **Agentes**: roles de tap instalados o privados de la sesión a los que el modelo pasa trabajo con `orchestration:tap`.
- **Prompts**: plantillas de prompt reutilizables que se ponen en cola con `/prompt <name>` (`[[prompts]]`).

Todos ellos los defines tú o los obtienes de un tap. La configuración predeterminada trae un comando (`reduce`).

## Comandos propios

Los comandos se lanzan con `/run <name> [input]` y se ejecutan por ACP (Agent Client Protocol). El modelo, el prompt de sistema y el acceso a
herramientas MCP están en la configuración `[[roles]]`: los comandos referencian roles con el campo `command`.

Un comando escrito como `octomind acp <role>` se ejecuta dentro del propio proceso de la sesión, así que no se arranca nada para él. Cualquier
otro programa se arranca como proceso hijo y debe hablar ACP por stdio. Los casos en que `octomind acp` sigue teniendo
proceso propio se enumeran en [Delegación a agentes](../integration/02-acp-protocol.es.md#delegación-entre-agentes).

### Configuración

El ejemplo de abajo es un comando ilustrativo: no viene de fábrica y requiere un rol `analysis`
correspondiente en `[[roles]]` (ver el ejemplo de rol más abajo):

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`, `output_mode` y `output_role` son **todos obligatorios**: no tienen valores predeterminados, así que omitir cualquiera
es un error de análisis TOML. Solo `workdir` tiene valor predeterminado (`"."`).

### Modos de entrada

Cómo recibe el comando la entrada de la conversación:

| Modo | Descripción |
|------|-------------|
| `"last"` | La última respuesta del asistente más tu entrada; sin entrada, `/run` usa tu último mensaje como entrada |
| `"all"` | Todos los mensajes salvo los de sistema, del más antiguo al más reciente, seguidos de la tarea actual |
| `"summary"` | Texto del asistente concatenado y truncado a 2000 caracteres, más la entrada actual y una petición de resumir |

### Modos de salida

Cómo afecta la salida del comando a la sesión:

| Modo | Descripción |
|------|-------------|
| `"none"` | Procesado intermedio; no modifica la sesión |
| `"append"` | Añade la salida como mensaje nuevo de la sesión |
| `"replace"` | Conserva el primer mensaje de sistema, reconstruye bienvenida e instrucciones e inserta todas las salidas del comando |
| `"last"` | Añade a la sesión solo la última respuesta (ignora varias salidas) |
| `"restart"` | Borra todos los mensajes e inserta solo la última salida del comando |

### Campos de un comando

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `name` | string | sí | Nombre del comando, escrito tras `/run` |
| `description` | string | sí | Propósito legible (aparece en la ayuda) |
| `command` | string | sí | Comando ACP que ejecutar: `octomind acp <role_name>` |
| `workdir` | string | no | Directorio de trabajo (el único campo con valor predeterminado: `"."`). Las rutas relativas se resuelven contra el directorio de trabajo de la sesión. |
| `input_mode` | string | sí | `"last"`, `"all"` o `"summary"` |
| `output_mode` | string | sí | `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | sí | `"assistant"` o `"user"`: rol de los mensajes de salida. Sin valor predeterminado; debe definirse. |

El campo `command` se separa por espacios en ejecutable y argumentos; no lo evalúa un shell. No
incluyas comillas de shell, tuberías ni asignaciones de entorno. Para una lógica de arranque compleja, apunta `command` a un ejecutable envoltorio que arranque el servidor ACP. El modelo, el
prompt de sistema y el acceso a herramientas los resuelve el rol hijo de ACP.

Ejemplo de definición de rol (en la configuración o en taps) al que apuntaría el comando `analysis` de arriba:
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### Uso

```text
/run
/run analysis Check the assumptions in this design
```

Todos los roles ven la misma lista `[[commands]]`; el valor `command` elige el rol que hace el trabajo.
Las palabras tras el nombre del comando son su entrada. Sin ellas, `/run` envía el último mensaje que escribiste.
Al llegar al límite de gasto por petición, el comando no arranca. Al llegar al límite de sesión, una sesión de terminal pregunta
antes y/N; una no interactiva no lo arranca.

## Agentes

Consulta [Delegar trabajo en roles de tap](../use-cases/05-multi-agent-delegation.es.md) para crear, ejecutar y guardar un especialista.

## Plantillas de prompt

Prompts reutilizables que envías con `/prompt <name>`. El texto se pone en cola y llega como un **mensaje de usuario** normal en el
siguiente turno, así que el modelo lo responde. Se envía exactamente como está escrito: las variables como `{role}` o `{model}` no se
sustituyen.

El campo `description` es opcional; los ejemplos de abajo lo definen, pero puede omitirse.

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### Uso

```text
/prompt
/prompt review
```

## Preguntas frecuentes

**¿Por qué mi comando no aparece en `/run`?** Ponlo en `[[commands]]`. Si su rol de destino ya existe, recarga la
configuración en Unix o reinicia Octomind. Si además añadiste una entrada `[[roles]]`, se rechaza la recarga entera;
reinicia. Después invoca `/run` de nuevo para listar los comandos cargados.

**¿Por qué no arranca un comando?** Confirma que su ejecutable está instalado y que su rol se resuelve. Definir un comando no define un rol.

```bash
octomind acp analysis --help
```

Esto comprueba la sintaxis de la línea de comandos; no arranca ni valida el rol propio. Inicia una sesión e invoca el
comando con una entrada pequeña para comprobar la ejecución:

```text
/run analysis Summarize the assumptions in the previous answer
```

**¿Por qué replace borró mi conversación?** `output_mode = "replace"` conserva el primer mensaje de sistema, reconstruye
bienvenida e instrucciones y sustituye la conversación anterior por las salidas del comando. Usa `append` cuando necesites conservar la
conversación.

## Referencia del código

- [Definiciones de fábrica](../../config-templates/default.toml)
- [Campos de comandos y preparación de la entrada](../../src/session/layers/layer_trait.rs)
- [Modos de salida de comandos](../../src/session/chat/command_executor.rs)
- [Ejecución de agentes](../../src/acp/driver.rs)
- [Cola de prompts](../../src/session/chat/session/commands/prompt.rs)

## Ver también

- [Herramientas MCP](07-mcp-tools.es.md)
- [Compresión del contexto](08-compression.es.md)
- [Flujos de trabajo](09-workflows.es.md)
- [Roles](06-roles.es.md)
- [Integración con editores](12-editor-integration.es.md)
