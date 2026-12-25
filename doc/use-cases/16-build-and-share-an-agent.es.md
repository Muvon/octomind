# Dar a tu equipo un agente reutilizable de revisión de publicaciones

Empaqueta un agente de revisión de publicaciones como un tap (carpeta o repositorio Git de agentes) para que cada revisión del
equipo siga la misma lista. Todo el equipo lo instala, y la lista incluye el despliegue y la reversión.

## El problema

Una persona del equipo sabe qué detalles de publicación importan, pero ese saber vive en sus prompts y comentarios de revisión. El resto
pide una revisión de publicación y recibe listas distintas, sin detalles de despliegue o reversión. Pon el método de revisión
en un agente con nombre que todos puedan instalar, dejando el nombre de producto de cada equipo fuera del manifiesto compartido.

## Qué vas a preparar

- [Andamiaje y registro de un tap](../integration/04-tap-system.es.md) con `octomind tap init`.
- [Un manifiesto de agente](../integration/04-tap-system.es.md) al que se llama por su nombre.
- [Entradas de entorno del manifiesto](../integration/04-tap-system.es.md) con `{{ENV:TEAM_PRODUCT}}`.
- [Sesiones interactivas y por tubería](../usage/05-sessions.es.md) con el mismo agente.
- [Distribución y eliminación de taps](../integration/04-tap-system.es.md) por GitHub o un directorio local.

## Requisitos previos

Usa Bash en macOS o Linux. Comprueba Octomind y tu inicio de sesión:

```bash
octomind --version
octomind login
octomind config --validate
```

La inicialización de taps usa Git y un andamiaje descargado del `muvon/tap` integrado. El validador del andamiaje puede
requerir Bash y Python con soporte TOML. Compruébalos antes de empezar:

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

Usa Python 3.11 o posterior para esa comprobación. Necesitas red para la primera descarga del andamiaje. Para compartir por
GitHub, inicia sesión en tu cuenta en el navegador y sigue sus
[instrucciones para crear repositorios](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository).
Los pasos de autoría local no requieren un token de GitHub.

## Pasos

### 1. Crear el tap bajo tu nombre de cuenta

Ejecuta esto desde un directorio padre donde guardes proyectos. Escribe tu nombre de usuario de GitHub cuando lo pida. `release-kit` es el
nombre corto del repositorio del tap; `release-reviewer` es el agente que creas en los pasos 2 y 3. Son
recursos que creas tú, no un tap público preexistente.

El comando crea `./octomind-release-kit`, valida el andamiaje generado, inicializa su repositorio Git y
lo registra en local. Genera un agente inicial en `agents/release-reviewer/default.toml`. Busca
ese directorio y nombre de agente en la salida.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. Localizar dónde va el agente

El agente inicial es `agents/release-reviewer/default.toml` dentro del tap. El directorio `release-reviewer` es el espacio de nombres del agente (el nombre que comparten sus habilidades y variantes). El archivo `default.toml` es su agente base, así que la etiqueta que ejecutas es `release-reviewer`. Añade las habilidades de revisión de publicaciones en `agents/release-reviewer/skills/`. Las capacidades, instaladores de dependencias, flujos
y Agent Plugins tienen sus propios directorios de nivel superior. Este agente solo necesita su manifiesto porque le darás la
nota de publicación en la conversación.

Inspecciona el inicial generado antes de sustituirlo:

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. Guardar el método de revisión de publicaciones

Sustituye `octomind-release-kit/agents/release-reviewer/default.toml` por este manifiesto completo. Guárdalo antes de ejecutar el
agente por primera vez para que la copia inicial en caché contenga tus instrucciones.

Las líneas de comentario `Title` y `Description` describen el agente cuando alguien busca uno. Octomind pone como `name` del
primer rol la etiqueta que sale del directorio, así que mantén el nombre que escribas coherente con la ruta.

`TEAM_PRODUCT` es una entrada no secreta. La sustitución pone su valor directamente en el prompt; no uses este campo para
credenciales. Omite un perfil de modelo para que cada instalador elija su modelo.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. Dar la entrada de producto y arrancar el agente

Usa el valor de producto de ejemplo en la primera ejecución. Cada persona puede exportar uno distinto sin editar el tap.
La misma entrada aparece en el mensaje de bienvenida, así que ves la sustitución antes de enviar una petición.

Si la variable no está definida, Octomind puede pedirte un valor y guardarlo en el `.env` del directorio actual.
Exportarla primero evita además las preguntas de entrada en ejecuciones por tubería. Usa texto simple sin caracteres delimitadores de TOML.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. Ejercitar el método de revisión

Escribe esta nota de publicación incompleta a propósito. Espera la revisión antes de introducir `/info` y `/exit`.

Espera los cuatro encabezados pedidos y preguntas sobre la evidencia de despliegue, verificación y reversión que falta.
`Needs details` es el veredicto pedido. Son criterios de aceptación del prompt, no una salida de modelo garantizada.
`/info` permite confirmar que el rol activo es `release-reviewer`.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. Comprobar que la entrada puede cambiar con independencia del manifiesto

Haz una segunda revisión con otro nombre de producto y una nota completa. El modelo debe evaluar la evidencia aportada
bajo los mismos encabezados. No debe afirmar que hizo él mismo el despliegue escalonado ni el simulacro de reversión.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. Publicar el manifiesto e instalarlo en otra máquina

En GitHub, crea un repositorio llamado exactamente `octomind-release-kit` en la cuenta del paso 1. Añade tu
`agents/release-reviewer/default.toml` en la misma ruta relativa con las
[instrucciones de subida de archivos](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository)
de GitHub. Guarda el cambio. Ese manifiesto basta para este agente; no referencia archivos del andamiaje.

Usa un repositorio público en este ejemplo. En una segunda máquina con Octomind instalado y sesión iniciada, introduce el
nombre de usuario de quien publica e instálalo. El instalador traduce `user/release-kit` a `user/octomind-release-kit` en GitHub.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. Quitar la instalación cuando termines de probar

Sal antes de la sesión. En el mismo shell donde está definido `TAP_OWNER`, quita el tap y mira la lista de registros.
Quitar un tap local conserva su directorio de origen. Quitar uno de GitHub deja su clon en disco. Ninguna operación
borra los manifiestos de agente en caché, así que quitar el registro no prueba por sí solo que la etiqueta ya no pueda ejecutarse.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## Comprobar que funciona

En tu máquina de autoría, deja registrado el tap local. Si lo quitaste en el paso 8, restáuralo antes con
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`. Luego envía una revisión pequeña:

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

Busca los cuatro encabezados de revisión, los detalles que faltan y `Needs details`. Confirma la sustitución del producto aparte
con el mensaje de bienvenida interactivo. Compara la misma entrada en la segunda máquina para comprobar el comportamiento compartido.

## Habilidad o variante

Un agente cubre todo un campo de trabajo y hace el trabajo él mismo. Una especialidad dentro del campo (un procedimiento, un formato, una
jurisdicción, una plataforma) es una habilidad del espacio de nombres del agente. Es lo predeterminado, y así está construido el tap
de la comunidad: 36 agentes base, cientos de habilidades propias de su espacio y ninguna variante.

Una variante (`<namespace>:<variant>`) es la excepción. Es para un tap privado y solo cuando una habilidad no baste.
Elige preguntando, por este orden:

1. ¿Necesita el agente instrucciones extra para un procedimiento, formato, jurisdicción o plataforma? Escribe una habilidad.
2. ¿Necesita herramientas extra sobre las del agente base? Escribe una habilidad que las traiga con `capabilities:` en su
   frontmatter.
3. ¿Necesita su propio prompt de sistema e identidad, su conjunto de capacidades (menos herramientas o distintas), su
   modelo o sus reglas de seguridad? Escribe una variante.

Consulta [Sistema de taps](../integration/04-tap-system.es.md#habilidad-o-variante) para la disposición de ambas.

## Variaciones

- **Compartir en local.** Da a alguien del equipo el directorio del tap. Puede registrarlo con
  `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` sin publicarlo.
- **Usar otro modelo.** Añade `-m octohub:auto` al comando run, o configura una asignación de modelo solo por nombre en `[taps]` como
  describe la guía de taps. Un manifiesto con modelo de rol explícito tiene prioridad sobre esa asignación.
- **Otro campo de trabajo.** Copia el método en un nuevo `agents/<name>/default.toml`, cambia el nombre de rol explícito
  para que coincida y aporta una lista adecuada al dominio de tu equipo.
- **Una especialidad.** Añade una habilidad propia en `agents/release-reviewer/skills/<skill>/SKILL.md`; se aplica al agente
  base y a todas las variantes del espacio de nombres.
- **Una variante.** Solo cuando una habilidad no baste (ver arriba): añade `agents/release-reviewer/strict.toml`, un
  manifiesto completo propio. Arráncalo con `octomind run release-reviewer:strict`; `octomind run release-reviewer`
  sigue arrancando el agente base.

## Solución de problemas

**La inicialización rechaza el destino.** Elige un destino vacío con `--dir ./release-kit-draft` o usa tu
directorio de tap existente. La inicialización rechaza directorios no vacíos e ID de tap ya registrados.

**El prompt antiguo sigue ejecutándose tras editar.** La etiqueta tiene una caché de manifiestos aparte, incluso con symlinks locales. Borra solo
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml` y empieza una sesión nueva. Poner únicamente
`cache_ttl_hours = 0` sigue permitiendo una respuesta en caché obsoleta mientras se refresca en segundo plano.

**La entrada de producto es errónea o la ejecución la pregunta.** Exporta `TEAM_PRODUCT` en el shell que arranca. Busca una
asignación posterior en el `.env` de usuario o de proyecto, que puede anular valores exportados. Una variable de entorno
explícitamente vacía se acepta como entrada vacía; no lanza una pregunta.

**La instalación desde GitHub no encuentra el agente.** Comprueba el prefijo `octomind-` del repositorio y la ruta exacta
`agents/release-reviewer/default.toml`. Otros taps pueden tapar el mismo nombre de agente, y la caché de manifiestos puede conservar una
resolución anterior. Mira `octomind tap` y el manifiesto en caché de la etiqueta antes de cambiar otra vez el prompt.

## Ver también

- [Sistema de taps](../integration/04-tap-system.es.md)
- [Roles](../usage/06-roles.es.md)
- [Sesiones](../usage/05-sessions.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Variables de entorno](../reference/04-environment-variables.es.md)
