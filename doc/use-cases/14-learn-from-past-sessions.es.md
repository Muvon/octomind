# Llevar las correcciones del proyecto a la siguiente sesión

Guarda las correcciones del proyecto como lecciones duraderas que el plugin Besydr añade al trabajo relacionado en futuras sesiones de Octomind. Una configuración nueva incluye Besydr por defecto.

## El problema

Corriges el enfoque de un agente el lunes, empiezas una sesión nueva el viernes y vuelves a ver el mismo error. La conversación
antigua contiene la corrección, pero la nueva petición no. Necesitas un registro duradero de la regla y una manera
de ver si ese registro llega de verdad al modelo cuando empieza un trabajo relacionado.

## Qué vas a preparar

- [Aprendizaje entre sesiones](../usage/13-learning.es.md), que aporta el plugin Besydr: extracción de lecciones, almacenamiento y
  recuperación. Consulta [la página de aprendizaje de Besydr](https://besydr.com/docs/learning).
- [`/done` y `/learning`](../reference/02-session-commands.es.md) para la extracción y la inspección de registros. `/learning`
  existe mientras el plugin está conectado.
- Un [directorio de configuración y un rol local](../usage/03-configuration.es.md) aparte para un ejercicio repetible.

## Requisitos previos

Usa un shell Unix en macOS o Linux y Python 3.11 o posterior. Necesitas el binario de Octomind instalado y tu inicio de sesión
actual. Este ejercicio usa `octohub:auto` y no requiere un servidor MCP de memoria externo.

```bash
octomind --version
octomind login
python3 --version
```

Un inicio de sesión existente indica que ya has entrado. Mantén abiertas la terminal y la sesión mientras termina la
extracción; `/done` programa trabajo en segundo plano en lugar de esperar a cada operación de memoria.

## Pasos

### 1. Crear un proyecto con una identidad estable

Las lecciones con ámbito usan el nombre de la carpeta raíz del repositorio (fuera de un repositorio, el nombre del propio directorio de trabajo) y
el nombre del rol. Usa este mismo directorio y rol
en ambas sesiones. No pongas la regla en `AGENTS.md` durante este ejercicio: eso también la suministraría al arrancar y
haría ambiguo el experimento de recuperación.

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Comprobar que Besydr está conectado y el aprendizaje activado

Octomind ya no aprende por sí solo; lo hace el plugin Besydr. Una configuración nueva lo incluye, así que aquí no hay nada que
activar. Comprueba que la configuración generada incluye el plugin y que su entrada no tiene `enabled = false`:

```bash
grep besydr .octomind-config/config.toml
```

Cuando el programa `besydr` no está instalado, Octomind lo descarga en el primer uso. Besydr lee la clave del hub de Octomind que
`octomind login` guarda. El aprendizaje está activado por defecto en la configuración de Besydr (`[learning] enabled = true`), y también
lo están sus reglas generadas (`[learning.evolution]`), que convierten lecciones en habilidades y salvaguardas; consulta
[la configuración de Besydr](https://besydr.com/docs/configuration). Pon ahí `[learning.evolution] enabled = false` para que
este ejercicio se quede solo en lecciones.

Guarda `.octomind-config/90-learning.toml`. Estas tablas de anulación completas se combinan con la configuración generada.

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Valida e inicia la primera sesión. El rol es local y está definido explícitamente arriba; no hace falta ningún tap de desarrollo.

```bash
octomind config --validate
octomind run memory_demo
```

### 3. Enunciar la corrección como regla de usuario duradera

Envía la primera línea como un mensaje y espera la respuesta. Después envía la segunda línea.
La regla nombra este repositorio para que el extractor tenga pruebas del ámbito de proyecto. Las lecciones breves requieren una cita literal
de un usuario real y una verificación aparte que la respalde; el consejo del propio agente no se convierte en regla de usuario.

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. Terminar la tarea e inspeccionar la extracción

Escribe `/done` tras la respuesta. Octomind comprime la conversación y avisa al plugin Besydr antes de quitar nada;
Besydr empieza entonces a extraer lecciones en segundo plano.

Usa `/learning list` de nuevo cuando termine el trabajo en segundo plano. Puede que no haya ningún registro nuevo: la extracción rechaza
el material sin respaldo o no reutilizable. No interpretes que el comando haya vuelto como prueba de que se guardó una lección.

```text
/done
/learning list
```

Busca la nueva regla en la lista sin filtrar. El ejemplo de abajo inspecciona la fila 1; sustitúyela por el número de fila actual sin filtrar
si tu regla aparece en otro sitio. `show` vuelve a cargar la lista sin filtrar, así que los números de fila filtrados no son fiables.
Busca el cuerpo de la regla, la ruta del archivo, el ámbito, la sesión de origen y las referencias de evidencia.

```text
/learning list
/learning show 1
```

### 5. Localizar los registros en disco

Cuando hayas inspeccionado la regla guardada, sal de la sesión. Espera primero a que termine la extracción: Besydr también extrae
cuando una sesión termina con normalidad, pero cerrar la terminal de golpe puede acabar el cliente antes de que informe del final.

```text
/exit
```

En macOS y Linux, el directorio de datos por defecto de Besydr es `~/.local/share/besydr`. En este ejercicio, las lecciones con ámbito viven
en `learning/octomind-learning-demo/memory_demo/`; las lecciones globales viven en `learning/_/`.
`BESYDR_DATA_DIR` mueve el directorio de datos de Besydr. `OCTOMIND_DATA_DIR` y la anulación de la ruta de configuración usada aquí
no lo mueven.

Ejecuta este comando para imprimir los directorios reales y las rutas de los registros Markdown activos sin suponer nombres de archivo generados:

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. Empezar una sesión nueva y observar la recuperación

Arranca desde el mismo directorio y con la misma ruta de configuración exportada. No uses una opción de reanudación: el experimento
necesita una conversación nueva. Ahora se pueden recuperar los registros con ámbito guardados para el mismo proyecto y rol.

```bash
octomind run memory_demo
```

Pregunta por el mismo trabajo sin repetir la regla. La respuesta debería conservar `customer_label` salvo que se pida
explícitamente un cambio de nombre. Después mira `/info`: con Besydr conectado, lista filas adicionales con lo que Besydr hizo en esta
sesión.

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. Distinguir un registro guardado de uno recuperado

`/learning list` muestra lo guardado. La recuperación es aparte: antes de cada petición tuya, Besydr elige lecciones y las añade
al contexto del agente. Las lecciones se ordenan por similitud de significado con tu petición. La primera petición de una
sesión también puede usar palabras clave de búsqueda, cuando el modelo de embeddings aún no está cargado o la comprobación de
relevancia está desactivada. Cada conjunto nuevo sustituye al anterior.

El conjunto tiene como máximo 2,000 tokens estimados, de los que las lecciones globales pueden usar 512 como mucho. Las lecciones se admiten enteras,
nunca recortadas, así que una lección guardada relevante puede quedar fuera por el orden o por falta de espacio.

Usa una petición relacionada nueva para volver a mirar la selección:

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## Comprobar que funciona

En la segunda sesión, inspecciona el registro sin filtrar y provoca otra petición relacionada:

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

Usa el índice real sin filtrar si no es 1. Una regla guardada con procedencia demuestra que el almacenamiento funcionó. Una respuesta que
conserva `customer_label` es coherente con la recuperación pero no la demuestra: el modelo puede llegar a la misma respuesta sin ayuda.
Una lección que Besydr deja fuera por falta de espacio o de relevancia cuenta como comprobación de recuperación fallida, aunque
el almacenamiento haya funcionado.

## Variaciones

- Para una preferencia de ámbito de usuario, di explícitamente que se aplica a todos los proyectos. El extractor decide el ámbito
  de forma conservadora; inspecciona `scope` en lugar de suponer que la regla pasó a ser global.
- Usa un rol de desarrollo existente para trabajo real. El agente `developer` usa `developer` como carpeta de
  lecciones; cambiar desde `memory_demo` no lleva a esa carpeta las lecciones con ámbito de este ejercicio.
- En sesiones más largas, la extracción también puede empezar cuando Octomind comprime por su cuenta. Besydr extrae cuando la
  compresión tiene éxito; no hay ningún ajuste que fuerce a convertir cada conversación en una lección.

## Solución de problemas

**No aparece ninguna lección tras /done.** Mantén el proceso abierto, espera a la extracción y vuelve a listar. Confirma que la entrada del plugin `besydr`
no está desactivada, que `[learning] enabled` es true en la configuración de Besydr y que la conversación
contiene una regla de usuario explícita y reutilizable.
El extractor y el verificador pueden rechazar correctamente una candidata; no hay ninguna operación garantizada de «guarda esta frase».

**La lección existe pero la siguiente sesión la ignora.** Comprueba la clave del proyecto (la carpeta que contiene `.git`) y el rol
base. La recuperación está limitada por la relevancia y el espacio; los datos del proyecto se recuperan como suposiciones que verificar, no como hechos
establecidos.

**La fila mostrada no es la coincidencia filtrada.** Ejecuta `/learning list` sin patrón e inspecciona el índice actual de la fila
que buscas. Las actualizaciones en segundo plano pueden cambiar el orden. `show` y `delete` usan la lista activa actual sin filtrar.

**Faltan registros antiguos en la lista activa.** La retención puede moverlos al directorio `.archive/` del ámbito.
Los registros fríos se conservan en disco y se consideran mediante una recuperación léxica acotada. El comando explícito
`/learning clear` borra los registros activos y fríos del rol y proyecto actuales; deja los globales.

## Ver también

- [Aprendizaje entre sesiones](../usage/13-learning.es.md)
- [Plugin Besydr](../usage/14-supervisor.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Configuración](../usage/03-configuration.es.md)
