# Inicio rápido: primeros pasos con el agente CLI Octomind

Instala Octomind, elige de dónde vienen sus modelos e inicia una sesión interactiva. Después aprende los comandos que necesitas
en el día a día.

## Empieza con dos comandos

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

El primer comando instala el binario. El segundo equivale a `octomind run`. En el primer arranque interactivo,
antes de que exista configuración, pregunta de dónde obtener los modelos:

| Opción | Qué ocurre |
|--------|--------------|
| Hub de Octomind (recomendado) | Ejecuta el acceso por navegador de `octomind login` y mantiene `octohub:auto` para los dos modelos. Pagas con créditos que compras por adelantado. |
| Un proveedor de la lista | Pide las claves que falten con entrada oculta, las guarda en el `.env` de usuario y te deja elegir modelos. |
| `local` | Usa un servidor de modelos en este equipo, en `localhost:11434` salvo que definas `LOCAL_API_URL`. No pide clave y lista los modelos que tiene ese servidor. |
| Omitir por ahora | Escribe la configuración predeterminada sin cambios (`octohub:auto`). |

Los proveedores cuya clave ya está en tu entorno salen primero. Tras elegir el modelo principal, la configuración pregunta si
la compresión debe usarlo también; responde `n` para elegirle un modelo más barato. Esc en la primera
pantalla equivale a Omitir.

Besydr, el programa que revisa el trabajo del agente, usa dos modelos propios, `octohub:auto` por defecto, que necesitan el hub. Octomind descarga Besydr cuando arranca la primera sesión. Si elegiste tu propio proveedor, ejecuta `octomind configure` de nuevo después: entonces pregunta `Set up Besydr's models now? [y/N]`, e `y` abre la configuración de Besydr.

Después el arranque carga el agente predeterminado, `assistant`, desde un tap (un repositorio de definiciones de agentes). Ejecuta
`octomind configure` para cambiar proveedores o modelos más tarde. Las ejecuciones no interactivas (entrada por tubería, `--format`,
`--daemon`) crean la configuración predeterminada sin preguntar.

El primer uso de un agente de tap descarga su definición y dependencias, así que necesita acceso a la red. Cuando aparezca el
prompt, pide a Octomind que inspeccione, explique, cambie o verifique el proyecto del directorio donde lo arrancaste.

## Usa tu propia clave

El hub es opcional. Ejecuta `octomind configure`, elige tu proveedor, introduce la clave y elige los modelos. Consulta
[Proveedores de IA](04-providers.es.md#usa-tus-propias-claves) para definir la clave y los modelos a mano.

## Prueba una primera tarea

Escribe una petición en el prompt de la sesión:

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind puede usar las herramientas activadas para el rol actual. Revisa las herramientas actuales antes de pedir ediciones de archivos, comandos
de shell o delegación; la definición descargada del agente decide cuáles tienes:

```text
/mcp
```

## Comandos de sesión esenciales

| Comando | Propósito |
|---------|---------|
| `/help` | Lista los comandos de sesión |
| `/info` | Muestra los detalles de sesión, tokens y costo |
| `/status [agents\|monitors\|jobs]` | Muestra la actividad en segundo plano |
| `/model <provider:model>` | Cambia el modelo de la sesión |
| `/image <path>` | Adjunta una imagen al siguiente mensaje |
| `/done` | Comprime la conversación ahora (con el plugin Besydr, inicia además la extracción de lecciones) |
| `/clear` | Limpia la terminal |
| `/copy [scope]` | Copia la última respuesta, o `assistant`/`user`/`all` |
| `/reply [N]` | Cita una respuesta anterior en el prompt para contestarla punto por punto; `>` al principio de una línea elige líneas sueltas |
| `/exit` | Sale de la sesión; `Ctrl+D` también sale de la entrada interactiva |

Por ejemplo, revisa lo que ha consumido la sesión, comprímela y sal:

```text
/help
/info
/status
/done
/exit
```

Consulta [Sesiones](05-sessions.es.md) para ejemplos de cambio de modelo y de adjuntar imágenes.

## Elige un rol o un agente de tap

El argumento posicional opcional de `octomind run` es una etiqueta:

- Un nombre como `developer` arranca el agente de tap con ese nombre de los taps configurados, salvo que una entrada local `[[roles]]` tenga el mismo nombre; el rol local tiene prioridad.
- Una etiqueta `<namespace>:<variant>` arranca una variante de un tap privado, por ejemplo `acme:reviewer`. Los taps agrupan los agentes en espacios de nombres: `developer` es el agente base del espacio `developer`, y `acme:default` es el agente base `acme`. Una variante que no existe da un error que lista las variantes del espacio. Para especializar un agente normalmente añades una habilidad, no una variante: [Habilidad o variante](../integration/04-tap-system.es.md#habilidad-o-variante).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

Un nombre selecciona un rol local configurado o, si no, un agente de tap. Consulta [Roles](06-roles.es.md) para un ejemplo completo de rol local y el [Sistema de
taps](../integration/04-tap-system.es.md) para ver cómo busca Octomind un nombre.

## Pon nombre a las sesiones y reanúdalas

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## Ejecuta sin interacción

Con `--format`, `octomind run` lee el prompt de stdin en lugar de abrir un prompt de sesión. Usa `plain` para texto o `jsonl` para eventos. El argumento
posicional es la etiqueta del agente, así que pasa el prompt por stdin:

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Una tubería en stdin también selecciona el modo no interactivo sin `--format`, con salida plana. Un stdin vacío es un error.

## Preguntas frecuentes

**¿Por qué el arranque necesita red?** Octomind descarga las definiciones de agentes del tap y puede instalar sus dependencias.
Las peticiones al modelo también necesitan llegar a tu proveedor. Ante un inicio de sesión fallido en una máquina sin interfaz:

```bash
octomind login --no-browser
```

**¿Por qué un comando dice que no se dio entrada?** Una ejecución no interactiva necesita un prompt no vacío por stdin:

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## Ver también

- [Configuración](03-configuration.es.md): personaliza modelos, roles, herramientas y límites
- [Proveedores de IA](04-providers.es.md): elige el hub de Octomind o configura credenciales de proveedor
- [Sesiones](05-sessions.es.md): gestiona sesiones interactivas y persistentes
- [Herramientas MCP](07-mcp-tools.es.md): mira qué herramientas puede usar un agente
