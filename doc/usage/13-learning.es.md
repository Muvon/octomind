# Aprendizaje entre sesiones: memoria del agente de una sesión a otra

El aprendizaje entre sesiones guarda como lecciones las correcciones y reglas que le das a un agente y añade a su contexto las que encajan
con una petición posterior. Octomind ya no lo hace por sí mismo. Lo
aporta el plugin Besydr. Esta página explica cómo conseguirlo, cómo desactivarlo y adónde fueron a parar los ajustes.

## De dónde viene

Besydr es un programa aparte que Octomind ejecuta como plugin. Una configuración nueva lo lista en la clave raíz `plugins`, y
Octomind descarga el programa en el primer uso cuando no está instalado. Consulta [Supervisor](14-supervisor.es.md) para ver cómo Octomind
lista y arranca el plugin y qué pasa cuando falla.

El aprendizaje está activado por defecto en Besydr. Las páginas de Besydr explican qué se guarda, cómo se extraen, recuperan y
retiran las lecciones y cómo inspeccionarlas:

- [Aprendizaje](https://besydr.com/docs/learning): clases de lección, ámbito, almacenamiento, recuperación, retención y reglas generadas.
- [Configuración](https://besydr.com/docs/configuration): los ajustes `[learning]` y `[learning.evolution]`.

## Comandos

Con Besydr conectado, el plugin registra `/learning` en la sesión, con los subcomandos `list`, `show`, `delete`,
`clear` y `evolution`. Están en la página de Besydr de arriba. Sin el plugin, Octomind no tiene comando `/learning`
y el comando oculto `octomind distill` ya no existe.

La extracción sigue a tu sesión: `/done` pide a Octomind que compacte la conversación, y Octomind avisa al plugin
antes de plegar nada.

## Cómo desactivarlo

Para desactivar solo el aprendizaje, pon `[learning] enabled = false` en el archivo de configuración de Besydr. Para desactivar Besydr
entero, pon `enabled = false` en su entrada de `plugins` en `config.toml` o quita la entrada. Sin plugin, Octomind
no conserva nada entre sesiones por su cuenta.

## Adónde fueron los ajustes

Las tablas `[supervisor.learning]` desaparecieron de `config.toml` en la versión 32 de la configuración. Cuando Octomind actualiza una
configuración, guarda sin cambios las tablas quitadas en `besydr-carry/supervisor.toml`, en la carpeta donde está
`config.toml`. Besydr lee ese archivo una vez, en su primera ejecución, y pasa los ajustes correspondientes a su
propio archivo de configuración.

Las lecciones que Octomind aprendió antes las importa Besydr en su primera ejecución. A partir de entonces viven en el directorio
de datos de Besydr.

## Ver también

- [Supervisor](14-supervisor.es.md)
- [Habilidades](15-skills.es.md)
- [Salvaguardas](18-guardrails.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
