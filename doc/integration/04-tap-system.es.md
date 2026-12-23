# Sistema de taps: comparte e instala agentes de IA reutilizables

Instala y crea agentes, habilidades, capacidades, flujos de trabajo y plugins reutilizables de Octomind con taps, sus paquetes de agentes
compartibles. Esta guía cubre la gestión de taps, la configuración de manifiestos y el comportamiento de la caché que necesitas al desarrollar un
tap.

## Gestionar taps

### Listar taps

```bash
octomind tap
```

### Añadir un tap

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

El directorio local debe existir ya. Usa `./` o una ruta absoluta para que el destino del enlace simbólico se resuelva bien.

### Quitar un tap

```bash
octomind untap myorg/my-agents
```

Quitar un tap local borra su registro y el enlace simbólico, conservando el directorio de origen. Quitar un tap de GitHub deja
su clon en disco. Ninguna de las dos operaciones vacía la caché aparte de manifiestos de agentes.

### Crear un tap nuevo

```bash
octomind tap init myorg/my-agents --agent my-agents
```

Crea un tap listo para usar a partir de la plantilla del tap predeterminado (`scaffolds/tap/` en el tap integrado descargado en local).
En un solo comando:

1. Renderiza la plantilla en `./octomind-my-agents/` (cámbialo con `--dir`), sustituyendo los marcadores `__TOKEN__` (como `__AGENT_NAME__`, el nombre del agente inicial) en
  rutas y contenidos. El renderizado falla si queda algún marcador sin resolver y rechaza un destino no vacío.

2. Ejecuta con `sh -c` el comando opcional configurado por `[post_create] validate` en `scaffold.toml`.
3. Inicializa un repositorio Git.
4. Registra el directorio como tap local.

`--agent` nombra el agente inicial y por defecto es el nombre del repositorio. El nombre son letras minúsculas, dígitos y guiones,
empezando por letra, así que no lleva `:`. El inicial se escribe en `agents/<name>/default.toml` y su etiqueta es `<name>`.
Arráncalo con ese nombre:

```bash
octomind run my-agents
```

Para elegir a la vez el directorio de salida y el agente inicial:

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

Al publicar, usa un ID de tap bajo tu propia cuenta de GitHub. La instalación remota espera un repositorio llamado
`octomind-<repo>`; para `myorg/my-agents`, es `myorg/octomind-my-agents`.

### Tap integrado

El tap predeterminado `muvon/tap` está siempre presente como **respaldo de última prioridad**. Se clona solo en el primer uso y no se
puede añadir (`tap muvon/tap` se rechaza) ni quitar (`untap muvon/tap` se rechaza).

La sección `[registry]` de tu configuración lo nombra junto con la revisión que se sirve:

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

Ambas claves vienen de tu configuración; Octomind no tiene respaldo integrado para ellas. La actualización de configuración las escribe desde la plantilla. Los taps que añadas con `octomind tap` siguen su rama predeterminada.

## Prioridad de taps

En una búsqueda de manifiesto sin caché, la prioridad es:

1. Taps añadidos por el usuario (en el orden en que se añadieron)
2. Tap predeterminado integrado (`muvon/tap`)

Cuando más de un tap ofrece el mismo nombre de agente, **gana el primer tap listado** y se emite una línea de registro
de nivel debug (`'…' found in multiple taps — using first match`). Las habilidades usan también la búsqueda «gana el primero». Las referencias de capacidades
sin prefijo en los manifiestos prueban primero el tap propio del agente; las referencias fijadas y las anulaciones de proveedor restringen además
la búsqueda de capacidades, como se describe abajo.

## Estructura de un tap

Un tap es un repositorio Git (o un directorio local) que contiene:

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

Cada directorio bajo `agents/` es un **espacio de nombres**. Su `default.toml` es el **agente base** del espacio de nombres, con la
etiqueta `<namespace>`. Cualquier otro `<variant>.toml` es una **variante**, con la etiqueta `<namespace>:<variant>`. La etiqueta
`<namespace>:default` es el agente base y su forma canónica es `<namespace>`. Un espacio de nombres puede tener variantes y ningún
`default.toml`. Una habilidad bajo `agents/<namespace>/skills/` pertenece a ese espacio de nombres. Consulta [Habilidades](#habilidades).

> Al trabajar con taps intervienen dos archivos distintos: el **repositorio del tap en disco** (el árbol de arriba: `agents/`,
> `deps/`, `capabilities/`, `workflows/` y `plugins/`) y **tu `config.toml`** (donde viven `[taps]`,
> `[capabilities]` y `[registry]`). Cada fragmento TOML de abajo indica a qué archivo pertenece.

## Manifiestos de agentes

Los manifiestos de agentes son archivos TOML en `agents/<namespace>/default.toml` (el agente base) y
`agents/<namespace>/<variant>.toml` (una variante). El espacio de nombres y la variante son letras minúsculas, dígitos y
guiones, empezando por letra. Un enlace simbólico bajo `agents/<namespace>/` no se lista como agente, pero el que apunta a un manifiesto del mismo
directorio por su nombre de archivo simple (`chief.toml -> default.toml`) es un **alias**: así un tap mantiene en funcionamiento un nombre de agente
antiguo. `<namespace>:chief` arranca el agente que hay tras el enlace, una sesión guardada con el nombre antiguo se reanuda como ese
agente, y el registro de nivel info dice `` `<tag>` is an alias of `<target>`; using `<target>` ``. El autocompletado de etiquetas y los listados
de agentes omiten el alias. Un enlace que apunta fuera de su directorio no es un alias, y un manifiesto real con el mismo
nombre es un agente propio que nunca se redirige. Un archivo `agents/<name>.toml` directamente bajo `agents/`
es un error que nombra la ruta que debe tener, `agents/<name>/default.toml`. Una variante es un manifiesto completo
por sí misma; no hereda nada del agente base. Para el descubrimiento, los comentarios de cabecera `# Title:` y `# Description:`
son obligatorios y alimentan la coincidencia de agentes de la herramienta `tap` (son el corpus de embeddings).
**No** los usa el autocompletado de shell de `octomind run`, que deriva la etiqueta solo del nombre del archivo:

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

El `name` del rol **siempre se inyecta desde la etiqueta**: el nombre del agente se escribe en el `name` de la primera entrada
`[[roles]]`, sobrescribiendo cualquier valor que declares ahí. Declara `name` por legibilidad, pero trata la etiqueta del nombre de archivo
como autoritativa. Los manifiestos pueden incluir cualquier sección de configuración: roles, comandos, servidores MCP, etc.

`octomind run <tag>` arranca ese agente. `octomind run developer` arranca `agents/developer/default.toml`, y `octomind run acme:reviewer` arranca `agents/acme/reviewer.toml` de un tap privado. Una variante desconocida es un error que lista los agentes del espacio de nombres. Una especialidad de un agente es una habilidad, y la variante es la excepción; consulta [Habilidad o variante](#habilidad-o-variante).

Si el rol necesita herramientas para gestionar su configuración (`mcp` / `skill` / `capability`), incluye `"runtime"` en
`server_refs`. Incluye `"orchestration"` para `tap`, `schedule` o `monitor`. La planificación la hace un plugin, no una herramienta, y
`core` solo hace falta para el `recall` condicional cuando la atención o el gobierno de compresión están activados.

## Habilidad o variante

Un agente cubre todo un campo de trabajo y hace el trabajo él mismo. Una especialidad dentro del campo (un procedimiento, un formato, una
jurisdicción, una plataforma) es una habilidad del espacio de nombres del agente. Es lo predeterminado, y así está construido el tap comunitario
`muvon/tap`: 34 agentes base, cientos de habilidades propias de cada espacio de nombres y ninguna variante.

Una variante (`<namespace>:<variant>`) es la excepción. Es para un tap privado, y solo cuando una habilidad no puede hacer el trabajo.
Elige preguntando, en este orden:

1. ¿El agente necesita instrucciones extra para un procedimiento, un formato, una jurisdicción o una plataforma? Escribe una habilidad.
2. ¿Necesita herramientas extra además de las del agente base? Escribe una habilidad que las aporte con `capabilities:` en su
   frontmatter.
3. ¿Necesita su propio prompt de sistema e identidad, su propio conjunto de capacidades (menos o distintas herramientas), su propio
   modelo o sus propias reglas de seguridad? Escribe una variante.

Una variante es un manifiesto completo por sí misma, así que todo lo que repita del agente base hay que mantenerlo sincronizado a mano.

## Habilidades

Cada habilidad de un tap vive en `agents/<namespace>/skills/<skill>/SKILL.md`. Su espacio de nombres propietario sale de esa ruta
e incluye al agente base y a todas las variantes. Octomind ignora el directorio antiguo `skills/` de primer nivel del tap
y cualquier `domains:` en el frontmatter de habilidades de tap. Mueve cada habilidad antigua bajo su espacio de nombres propietario y quita ese
campo; el filtro `domains` de las capacidades, que es aparte, no cambia.

Las reglas, los pasos de flujos, `OCTOMIND_SKILLS` y las cargas por nombre sin prefijo solo pueden activar habilidades de tap en su espacio de nombres propietario.
Las listas manuales incluyen todos los espacios de nombres de taps instalados. Usa `/skill <namespace>/<name>` o la herramienta `skill` con la
misma referencia para tomar prestadas instrucciones de otro espacio de nombres sin activar capacidades ni validadores.
Ejecuta o delega en el especialista para el trabajo que necesite sus herramientas. Consulta [Habilidades](../usage/15-skills.es.md).

Las habilidades **no son solo de taps**. Se resuelven (gana la primera, sin duplicados por nombre) desde, en orden: taps, luego
`<workdir>/.agents/skills/` y luego `~/.agents/skills/`. Después se buscan las habilidades de Agent Plugins, seguidas de las habilidades
que genere un plugin como Besydr. Las fuentes posteriores no pueden ocultar una habilidad escrita por un autor que ya se encontró por nombre.
La regla de propiedad de taps no cambia estas fuentes. Las [habilidades por MCP](../usage/07-mcp-tools.es.md#skill-gestión-de-habilidades-de-taps)
son un mecanismo aparte: la herramienta `skill` las carga desde servidores conectados, no desde directorios de taps.

Una habilidad puede declarar `capabilities: [...]` en su frontmatter. La activación completa carga sus servidores; una carga manual
entre espacios de nombres no. Olvidar una habilidad libera las referencias a servidores que retenga; el contenido inyectado antiguo se
limpia en la siguiente compresión.

### Estructura de una habilidad

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### Usar habilidades en la sesión

Las llamadas MCP a `skill` usan estos argumentos JSON. Primero lista las habilidades y luego usa un nombre instalado exacto (aquí, `code-review`):

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

Para instrucciones de autoría y ejemplos completos de `SKILL.md`, consulta [Habilidades](../usage/15-skills.es.md).

Al activarse, las instrucciones de la habilidad y un catálogo de recursos (scripts, referencias y assets) se inyectan en el
contexto; las rutas de los recursos son absolutas.

## Marcadores de manifiesto

Los marcadores INPUT y ENV se resuelven durante la [canalización de resolución](#desde-la-cli), antes de los scripts de dependencias y de la
inicialización MCP. CWD se resuelve después, al renderizar los prompts. Escapa cualquier literal que no quieras sustituir duplicando
las llaves (`{{{{INPUT:KEY}}}}`).

- **`{{INPUT:KEY}}`**: almacén de valores persistente. Se le pide al usuario **una vez**, se guarda en `inputs.toml` bajo la
  raíz de datos y se reutiliza en cada ejecución posterior. Úsalo para credenciales o IDs que quieras introducir una sola vez. (El ámbito no interactivo
  del resolvedor falla ante valores ausentes. Una ejecución de tap servida dentro del proceso de la sesión está en ese ámbito; un proceso
  `octomind acp` arrancado por su cuenta no. Rellena las entradas antes de ejecutar sin supervisión.)

- **`{{ENV:KEY}}`**: variable de entorno. Si `KEY` está definida, aunque sea como cadena vacía, se usa directamente; si no,
  se le pide al usuario y el valor se añade a `./.env` en el directorio actual (se carga solo en la siguiente ejecución) y
  se define en el proceso actual.

- **`{{CWD}}`**: el directorio de trabajo actual del runtime (lo resuelve la capa de marcadores de prompts, p. ej. dentro del
  prompt `system` de un rol).

Cuando un agente llama a `tap(action="run", prompt=…)`, el runtime elige el agente destino entre los que ese llamante puede alcanzar:

- Un agente base con la capacidad `orchestration` alcanza las variantes de su propio espacio de nombres, sin cabecera.
- La cabecera `# Uses:` de un agente base añade agentes: una lista separada por comas cuyas entradas son `<namespace>`,
  `<namespace>:<variant>` o `*` para todos los demás agentes, variantes incluidas. Un agente con la cabecera declara la
  capacidad `orchestration`. Una entrada vacía, el nombre del propio agente o un agente inexistente es un error al cargar
  el agente.
- Una variante no tiene cabecera `# Uses:` (el runtime no la lee) y solo alcanza copias de sí misma.
- Un llamante que no es un agente de tap, como un rol de tu configuración local, alcanza todos los agentes instalados.

```toml
# agents/assistant/default.toml
# Uses: *
```

En el tap comunitario, `assistant` es el único agente con `# Uses: *`; los demás con `orchestration` listan los agentes que asumen parte de su trabajo. Desde el checkout del tap, ejecuta `grep -H '^# Uses:' agents/*/default.toml` para ver los traspasos actuales. Un agente que no alcanza a ningún otro puede aún arrancar copias de sí mismo con `tap` (ver [Desde dentro de una sesión](#desde-dentro-de-una-sesión-la-herramienta-de-orquestación-tap)).

Por ejemplo, usa en un manifiesto una etiqueta de proyecto guardada y una URL de servicio aportada por el entorno:

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

Ejecútalo una vez en modo interactivo para responder a `PROJECT_LABEL`; un `.env` existente se carga al arrancar la CLI y sustituye los valores
del entorno del proceso, así que mantén su `SERVICE_URL` coherente con el valor que quieres:

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## Dependencias (`[deps]`)

Los manifiestos de agentes (y los archivos de proveedor de capacidades) declaran dependencias de herramientas externas en `[deps] require`:

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

Cada entrada es una cadena `org/tool` que se asigna a un script en `<tap_root>/deps/<org>/<tool>.sh` (p. ej. `local/git` a
`deps/local/git.sh`). Los nombres planos no se rechazan por sintaxis; se resuelven a `deps/<name>.sh` y funcionan solo
si el archivo existe. Los scripts:

- Se ejecutan en orden, con `bash`, **en cada resolución** de una etiqueta de agente (no solo en la primera), así que deben ser
  **idempotentes**: salir con `0` de inmediato si la herramienta ya está instalada, y distinto de cero para abortar.
- Se ejecutan **después** de resolver los marcadores `{{INPUT}}`/`{{ENV}}` y **antes** de la inicialización MCP.
- Contrato de ejecución: stdin es nulo, stdout se suprime (reservado para Octomind), stderr se captura y se informa en
  el mensaje de error si falla; salida `0` = bien, distinta de cero = abortar con error.

Un script de comprobación en `deps/local/git.sh` puede fallar con claridad cuando falta su requisito:

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## Capacidades

Una capacidad descubrible en ejecución necesita metadatos y al menos un archivo de proveedor:

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml` lleva los metadatos que comparten todos los archivos de proveedor:

| Clave | Requisito | Comportamiento |
|-----|-------------|----------|
| `triggers` | Array no vacío | Frases para la activación automática semántica; la carga en ejecución rechaza activadores ausentes o vacíos. |
| `domains` | Array opcional de espacios de nombres; vacío significa universal | La activación en ejecución exige que el espacio de nombres del agente en marcha esté listado, como `developer` para `developer` y `developer:acme`. |

El filtro de dominio se aplica a la activación automática en ejecución, a `capability list`/`discover`/`enable` y a
`OCTOMIND_CAPABILITIES`. La expansión estática `capabilities = [...]` de un manifiesto de agente lee directamente el cableado del proveedor
y no aplica este filtro de metadatos. Cada archivo de proveedor lleva `[deps]`, las referencias y los filtros de herramientas de `[roles.mcp]`
y definiciones `[[mcp.servers]]` opcionales.

Para `capabilities/git-tools/config.toml`:

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

Guarda los archivos de la capacidad bajo el tap `octomind-my-agents` creado antes y conserva el script `deps/local/git.sh`
del ejemplo de dependencias. Estas claves de metadatos las analiza el registro, no como configuración de primer nivel de Octomind.
Crea el proveedor predeterminado:

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

Es una capacidad solo de dependencias: activarla comprueba que Git está instalado y no expone herramientas MCP extra.
Un proveedor puede además enlazar un servidor configurado existente para la expansión estática de manifiestos:

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

Aquí `[roles.mcp]` es un fragmento de proveedor que consume la expansión de manifiestos, no una declaración de rol. En un manifiesto de agente,
conserva `[[roles]]` con un `name` explícito. Activar una capacidad en ejecución requiere un cableado `[[mcp.servers]]` concreto o
dependencias que instalar; un fragmento con solo referencias es para la expansión estática de manifiestos.

### Referenciar capacidades

Las referencias de capacidades (`capabilities = [...]` en un manifiesto de agente, `capabilities: [...]` en el frontmatter de una habilidad,
`capability(action="enable", name="git-tools")` y `OCTOMIND_CAPABILITIES`) aceptan las mismas tres formas:

- `git-tools`: se busca en los taps en orden y gana la primera coincidencia (un manifiesto de agente prueba antes su propio tap).
- `octomind/git-tools`: solo busca en el tap base integrado; falla si no incluye esa capacidad.
- `myorg/git-tools`: fijada al primer tap conectado cuyo propietario sea `myorg`.

Fijar importa cuando un tap de terceros incluye una capacidad con el mismo nombre que una base: una referencia sin prefijo
se resuelve al tap que aparezca primero. Los scripts `[deps]` de una capacidad fijada se ejecutan contra su propio tap, no el del
agente que la referencia. Las anulaciones de proveedor (abajo) y el registro de capacidades activas usan el nombre sin prefijo, así que
`myorg/git-tools` y `git-tools` son la misma capacidad una vez cargadas.

Por ejemplo, sustituye el `agents/developer/default.toml` anterior de tu tap local por este manifiesto. Pon las referencias de capacidades
en el primer nivel, antes de cualquier cabecera de tabla:

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

Para activar en ejecución, lista primero las capacidades disponibles y elige un nombre exacto:

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

Para pedirla al arrancar con un rol del dominio developer:

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### Anulaciones de proveedor

Para elegir un proveedor alternativo, crea antes su archivo. Este ejemplo usa la misma comprobación de dependencias:

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

Después selecciona ese proveedor en `config/config.toml`:

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

Esto selecciona `capabilities/git-tools/local.toml` dentro del tap. Sin la anulación, el archivo es `default.toml`.

## Anulaciones de modelo

Define en tu configuración un modelo preferido para agentes de tap concretos:

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

Una clave es una etiqueta o un espacio de nombres. `"acme:reviewer"` se aplica a esa variante; `"acme"` al agente base y a
toda variante sin clave propia, y una etiqueta exacta prevalece sobre su espacio de nombres. Una clave escrita con un alias del agente se aplica después de la etiqueta exacta y
antes del espacio de nombres.

Esto sustituye solo el nombre del modelo principal para `octomind run my-agents`; los demás parámetros heredan `[model]` salvo que
el rol los sustituya. Ganan los campos explícitos en ejecución, luego el perfil de rol del manifiesto, luego la asignación por nombre de tap y luego
`[model]`.

## Usar agentes de tap

### Desde la CLI

Ejecuta un agente de tap por su nombre:

```bash
octomind run my-agents
```

Usa el agente inicial creado antes. Descubre las etiquetas instaladas en tu máquina con:

```bash
octomind complete run
```

`octomind run` sin argumento arranca el `default` de la configuración, que es `assistant`. Si tu configuración define un rol con el mismo nombre que un agente de tap, ese rol tiene prioridad. Lo mismo vale para `octomind acp` y el comando `/role`. El parámetro `role` de `tap(action="run")` selecciona un rol de tap instalado o privado de la sesión, nunca un rol de configuración local. Una etiqueta con `:` que ningún tap tiene es un error: lista los agentes del espacio de nombres o dice que la etiqueta no está en ningún tap instalado.

Para definir un especialista privado de la sesión, llama a `tap(action="create")` y ejecuta la etiqueta de rol devuelta. El especialista no tiene herramientas salvo que se le concedan explícitamente. `tap(action="persist")` lo guarda en el tap personal sin pedir aprobación, y `tap(action="unpersist")` lo borra; consulta el [ejemplo de delegación](../use-cases/05-multi-agent-delegation.es.md).

Para arrancar un agente en una sesión de solo lectura (los scripts configurados por el usuario, como hooks de salvaguardas, siguen ejecutándose; `/run` y `/workflow` se rechazan), añade `--readonly`; consulta [Sesiones de solo lectura](../usage/05-sessions.es.md#sesiones-de-solo-lectura).

Cuando un nombre se resuelve a un agente de tap, Octomind ejecuta toda la canalización de resolución:

1. **Obtener** de los taps el manifiesto del agente que coincida (gana el primero; en caché local, ver [Caché de
  manifiestos](#caché-de-manifiestos))

2. **Expandir capacidades**: cualquier `capabilities = [...]` declarado en el manifiesto se resuelve y fusiona (ver
  [Referenciar capacidades](#referenciar-capacidades)). Una capacidad cuyo cableado referencie un `{{ENV:KEY}}` sin definir
  o vacío se omite con sus dependencias y servidores, el mismo filtro que aplica la activación automática, así que el agente arranca
  sin esa herramienta en lugar de pedir su clave.

3. **Resolver marcadores**: se sustituyen `{{INPUT:KEY}}` (se pide una vez y se guarda) y `{{ENV:KEY}}` (valor del entorno, incluida
  una cadena vacía explícita, o el valor de respaldo que se pide al usuario y se guarda en `.env`) (ver [Marcadores de
  manifiesto](#marcadores-de-manifiesto))

4. **Ejecutar scripts de dependencias**: cualquier script de `[deps] require = [...]` se ejecuta antes de iniciar MCP (ver
  [Dependencias](#dependencias-deps))

5. **Inyectar la etiqueta** como nombre de rol (el nombre del agente pasa a ser el `name` del rol)
6. **Fusionar** el manifiesto en la configuración e iniciar la sesión

Si un manifiesto necesita un valor ausente, la resolución puede preguntar por stderr antes de que empiece la sesión. Aporta las credenciales
antes de automatizar agentes ACP y ejecuciones de tap; no esperes que su stdin permita introducir credenciales de forma interactiva.

### Desde dentro de una sesión: la herramienta de orquestación `tap`

Dentro de una sesión en marcha, el modelo puede pasar una tarea a otro agente con la herramienta `tap` del servidor integrado `orchestration`.
El runtime empareja el prompt con un agente. El modelo también puede nombrar uno con `role`, un nombre de agente. Un agente puede arrancar así copias de sí mismo (`role` con su propio nombre, o sin `role` cuando no alcanza a ningún otro agente), y `readonly: true` arranca una copia de solo lectura.

El agente arrancado sabe que informa a otro agente, porque octomind añade una sección `<delegated_run>` a su prompt de
sistema. Nadie puede responderle a mitad de la ejecución, así que no pregunta: toma la lectura más razonable del encargo, termina
y declara sus supuestos. Un paso reservado al sí explícito del usuario (borrar, desplegar, enviar, publicar, pagar) queda
sin hacer salvo que el encargo nombre ese paso exacto, y el mensaje final lo indica. El mensaje final empieza por el
resultado. Por tanto, un encargo lleva la tarea, las pruebas y los criterios de aceptación, y no necesita líneas de «no preguntes» ni
«devuelve el resultado completo». Las ejecuciones con tubería y JSONL, incluidos los pasos de flujos, reciben las mismas reglas en una
sección `<autonomy>`.

Estos son objetos de argumentos JSON para llamadas MCP separadas:

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

Usa el `id` real que devuelve `run` en lugar del ID ilustrativo de abajo:

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

Cuando una ejecución se haya detenido o terminado, reanúdala dentro de la misma sesión padre:

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` sustituye opcionalmente el modelo del hijo sin cambiar el rol. Si se omite, una ejecución nueva usa el modelo configurado y una reanudada conserva el suyo guardado.

`effort` sustituye opcionalmente el nivel de razonamiento del hijo (`none`, `low`, `medium`, `high`, `xhigh` o `max`). Si se omite, una ejecución nueva usa el nivel configurado del rol y una reanudada conserva el nivel con el que empezó.

`workdir` es por defecto el directorio de la sesión padre. La reanudación reutiliza el rol y el workdir originales y rechaza un
trabajo que ya está en marcha. Los trabajos se siguen en la sesión padre, así que `list` es una lista de ejecuciones, no el catálogo de roles instalado.

Para activar capacidades que coincidan con una intención en la sesión actual, usa la acción adicional de `capability`:

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

Cada `run` devuelve un id de ejecución con la forma `tap-<role-with-dashes>-<word>-<word>` (p. ej.
`tap-my-agents-red-door` para `my-agents`). Ninguna ejecución recibe el mismo par de palabras, y las vecinas no comparten
ninguna. Usa ese id para `stop` una ejecución o para reanudarla (pásalo como `session` en un `run` posterior).

Sin `role`, `run` [compara el encargo](../usage/07-mcp-tools.es.md#emparejado-de-agentes) primero con las cabeceras de los agentes
alcanzables y después con una mezcla de cabeceras y metadatos de habilidades propias de todo el catálogo. Solo puede ganar un agente alcanzable.
El juicio de un plugin no puede anular al puntuador. Si ninguna pasada coincide, `run` no arranca nada y devuelve
un error que empieza por `No agent was matched to this task.` con las cabeceras alcanzables más cercanas. Un `role` alcanzable nombrado
explícitamente omite la coincidencia. La coincidencia necesita el modelo de embeddings local. Las ejecuciones corren siempre en
segundo plano; la respuesta llega como mensaje de usuario en el siguiente turno. Consulta [Herramientas MCP:
`tap`](../usage/07-mcp-tools.es.md#herramienta-tap-ejecutar-agentes-de-taps) para el esquema completo.

## Preguntas frecuentes

| Síntoma | Qué comprobar |
|---------|---------------|
| Falla la clonación desde GitHub | El tap `user/repo` corresponde a `user/octomind-repo`; revisa ese repositorio y tus credenciales de Git. |
| Los cambios locales no aparecen | Los enlaces simbólicos son en vivo, pero gana una caché de manifiesto reciente. Revisa el archivo en caché de la etiqueta. |
| Un agente de un tap quitado aún se resuelve | Quitar un tap no borra los manifiestos en caché. |
| El descubrimiento falla por metadatos | Añade comentarios de cabecera `# Title:` y `# Description:` no vacíos antes de la primera tabla TOML. |
| Una ejecución en segundo plano espera antes de inicializarse | Rellena de forma interactiva los valores INPUT y ENV antes de usar ACP. |
| Una capacidad no está disponible | Revisa el archivo de proveedor elegido, el nombre y prefijo exactos y el filtro de dominio. |
| Una anulación de modelo parece ignorarse | El nombre de modelo explícito de un rol y la anulación en ejecución tienen prioridad sobre `[taps]`. |

Para experimentos de caché de corta duración, usa esto en `config/config.toml`:

```toml
[registry]
cache_ttl_hours = 0
```

Un archivo existente se sigue devolviendo antes de refrescarlo en segundo plano. Para forzar una lectura síncrona de un manifiesto
editado en local, borra solo su copia en caché:

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## Almacenamiento

Todas las rutas de abajo son relativas a la raíz de datos: `OCTOMIND_DATA_DIR` si está definida; si no, `~/.local/share/octomind` en
macOS/Linux o `%LOCALAPPDATA%/octomind` en Windows. Los registros de taps se guardan en `taps.toml`; `[taps]` en
`config/config.toml` guarda anulaciones de modelo, no la lista de orígenes del registro. Los taps viven en `taps/`. Un tap llamado `user/repo`
vive en `taps/<user>/octomind-<repo>/`: el primer segmento de la ruta es el usuario, y todos los directorios de repositorio llevan el prefijo
`octomind-`:

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

Los taps de GitHub se clonan desde `github.com/<user>/octomind-<repo>` (fíjate en el prefijo `octomind-` del nombre del repositorio) y se sincronizan
durante la carga completa de taps, como mucho cada 15 minutos y al instante en la primera ejecución de una versión nueva de octomind. El descubrimiento
en la ruta crítica usa los datos ya locales sin sincronizar. Los taps locales son enlaces simbólicos en vivo, pero la resolución de agentes sigue usando la
caché de manifiestos aparte de abajo. El `muvon/tap` predeterminado se clona solo en el primer uso.

El clon de un tap de GitHub es un espejo de solo lectura: cada sincronización lo restablece a la rama predeterminada de origen (el tap integrado, a `[registry] ref`), descartando los cambios
locales, los commits locales y los archivos nuevos. Si falla la sincronización del tap integrado, Octomind imprime una línea por stderr (`Could not update tap …; the previous checkout is still in use`) y reintenta en el siguiente arranque. Para personalizar agentes, usa un tap local o haz push al repositorio del tap.

La sincronización corre en segundo plano. Un nombre de agente que el clon aún no tiene espera a la sincronización que inició
esa ejecución, hasta 30 segundos, y luego se busca otra vez, así que un agente publicado desde la última sincronización se resuelve al
primer intento.

### Caché de manifiestos

Los manifiestos de agentes obtenidos se guardan en caché aparte de los repositorios de taps, en:

```text
agents/<tag>.<source>.toml
```

El `:` de una etiqueta de variante se escribe como `_`, así que `acme:reviewer` se guarda como `agents/acme_reviewer.<source>.toml`. `<source>` es el tap de donde vino el manifiesto; para el tap integrado incluye además el `[registry] ref`, con los caracteres distintos de letras, dígitos, `-` y `.` escritos como `_`. Un manifiesto guardado desde otro tap o ref es un archivo distinto, así que cambiar `[registry] tap` o `ref` nunca sirve uno antiguo.

La vida de la caché la controla `[registry] cache_ttl_hours` de tu configuración (por defecto `24`):

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

Cuando un manifiesto en caché está **vigente**, se usa directamente. Cuando está **caducado pero presente**, se devuelve la copia en caché
de inmediato y se refresca en segundo plano, así que un cambio puede quedar oculto hasta que caduque y el refresco en segundo plano
termine bien. Cambiar la prioridad de los taps o quitar uno no invalida esta caché indexada por etiqueta. Cuando no hay caché, el
manifiesto se obtiene de forma síncrona de los taps (gana el primero) y se escribe en la caché.

Las respuestas `{{INPUT:KEY}}` persistidas viven junto a la caché en `inputs.toml` bajo la raíz de datos.

> Se acepta una etiqueta `<name>@version` (se analiza el segmento `@version`), pero hoy no se usa: la fijación de versiones
> aún no se aplica.

## Ver también

- [Gestión de taps](../../src/agent/taps.rs), [plantillas](../../src/agent/tap_scaffold.rs) y [resolución de
  manifiestos](../../src/agent/resolver.rs).

- [Análisis del registro y las capacidades](../../src/agent/registry.rs), [sustitución de entradas](../../src/agent/inputs.rs),
  [scripts de dependencias](../../src/agent/deps.rs) y [herramienta tap](../../src/mcp/orchestration/tap.rs).

- [Herramientas MCP](../usage/07-mcp-tools.es.md): argumentos de tap, runtime y agentes.
- [Habilidades](../usage/15-skills.es.md): reglas de autoría y activación.
- [Flujos de trabajo](../usage/09-workflows.es.md): archivos de flujos de taps y ejecución por CLI.
- [Referencia de configuración](../reference/03-config-reference.es.md): ajustes de roles y modelos.
- [Protocolo ACP](02-acp-protocol.es.md): protocolo que usan las ejecuciones de tap, dentro del proceso de la sesión o por el stdio de un hijo.
