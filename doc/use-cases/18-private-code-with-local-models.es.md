# Mantener el código privado en sesiones con modelos locales de Ollama

Configura sesiones con modelos locales en Ollama que mantengan el código privado en tu máquina y hagan explícito cualquier cambio a un modelo en la nube.

## El problema

Necesitas ayuda para entender código privado, pero tu equipo no puede enviarlo a un modelo alojado. También puedes querer que las
explicaciones rutinarias usen tu propia máquina en vez de una API de pago. Elegir un nombre de modelo que parezca local no basta: importan
el endpoint, las peticiones internas al modelo y cualquier cambio posterior a un rol en la nube.

## Qué vas a preparar

- [Enrutado al proveedor Ollama](../usage/04-providers.es.md) con un `OLLAMA_API_URL` local explícito.
- [Una configuración aislada](../usage/03-configuration.es.md) con un modelo principal local, un modelo local para la compresión
  (que acorta una conversación larga) y el plugin Besydr desactivado.
- [Selección de modelo por rol](../usage/06-roles.es.md) para conversaciones privadas y públicas.
- [Una asignación de modelo de tap](../integration/04-tap-system.es.md) para un agente que escribes en local.
- [Anulaciones e inspección en ejecución](../reference/02-session-commands.es.md) con `-m` e `/info`.

## Requisitos previos

Usa Bash en macOS o Linux. Comprueba Octomind, tu inicio de sesión para el ejemplo en la nube posterior y las utilidades usadas para
configurar el tutorial:

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

Instala Ollama y descarga un modelo que tu máquina pueda ejecutar con su [documentación de la CLI](https://docs.ollama.com/cli).
Elige un modelo guardado en local, no uno en la nube. Comprueba el comando instalado y la lista de modelos del servidor:

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

El último comando debe devolver un array `models` con el modelo elegido, como documenta la
[API de listado de modelos](https://docs.ollama.com/api/tags) de Ollama. La disponibilidad de modelos, los requisitos de memoria y las funciones admitidas
dependen de tu instalación. Introducirás el nombre instalado real en vez de descargar aquí uno fijo.
El arranque de taps necesita además Git y red inicial para descargar su tap de respaldo integrado.

## Pasos

### 1. Desactivar las funciones en la nube de Ollama

Sigue las [instrucciones para desactivar la nube](https://docs.ollama.com/faq) de un servicio existente y reinícialo. Confirma
que sus registros contienen `Ollama cloud disabled: true`. El ajuste debe llegar al proceso del servidor de Ollama, no solo a Octomind.

Si ejecutas el servidor a mano, detén antes la instancia existente y lanza esto en una terminal aparte. Déjala corriendo mientras continúas en la terminal original:

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. Elegir el modelo instalado y el endpoint local

Escribe un nombre de modelo exactamente como lo lista `ollama ls`, sin prefijo de proveedor `ollama:`. El shell añade el prefijo para
Octomind. Por ejemplo, `ollama:glm-5.3` aparece en la guía de proveedores, pero solo sirve si tu servidor puede alojar
ese modelo. Elige el que ya tengas.

Por defecto, los modelos `ollama:` envían las peticiones a `https://ollama.com/v1/chat/completions`, que es la nube de Ollama.
Define tú la URL local completa de Chat Completions. Ollama documenta esta API en [compatibilidad con OpenAI](https://docs.ollama.com/api/openai-compatibility).

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. Crear una configuración aparte para estas sesiones

Crea un directorio de experimento nuevo fuera de tu repositorio privado. Octomind genera su configuración predeterminada completa
cuando el directorio de configuración indicado no tiene archivos TOML. Tu inicio de sesión sigue disponible porque esto cambia solo
la ubicación de la configuración, no el directorio de datos.

La validación inicial genera y comprueba los valores; no envía ningún prompt con código. Deja abierto este shell porque
los comandos siguientes usan sus variables de entorno.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. Guardar la configuración de enrutado de modelos

Guarda esta superposición completa en `octomind-private-lab/settings/privacy.toml`. Se fusiona con el `config.toml` generado.
El paso siguiente sustituye el nombre local de ejemplo por tu elección real antes de empezar ninguna conversación.

El modelo principal y el de compresión quedan en local. El plugin Besydr está desactivado: hace sus propias llamadas al
modelo, con sus propios modelos (por defecto `octohub:auto`, el hub de Octomind en la nube), y les envía texto de la sesión. El rol privado
tiene su propia tabla de modelo; el público usa el hub de Octomind. Las referencias de servidores vacías y la activación
automática desactivada mantienen el ejemplo centrado en texto pegado. Arráncalo en este directorio nuevo, sin herramientas ni
instrucciones de proyecto.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. Poner tu modelo local y confirmar el endpoint

Este pequeño script sustituye todos los modelos locales de ejemplo en la superposición. El entrecomillado de cadenas JSON produce también una cadena
básica de TOML válida para un identificador de modelo corriente. Solo escribe `settings/privacy.toml`.

Guarda además un `.env` de proyecto con el endpoint explícito. Octomind carga el `.env` de usuario tras los valores exportados y después
el `.env` del proyecto. La asignación del proyecto evita que un endpoint antiguo de usuario redirija esta sesión.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. Verificar una respuesta local antes de pegar código privado

Usa una sesión nueva. `-m` elige el modelo principal de esta ejecución. La compresión sigue usando el modelo de la
superposición que acabas de guardar.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

Escribe cada entrada por separado. `/info` debe mostrar tu modelo `ollama:` y el rol `private_review`. Usa primero este ejemplo
inofensivo y vuelve a inspeccionar tras la respuesta. La explicación correcta es que el corte excluye el último elemento.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. Aplicar una asignación solo por nombre a un agente de tap

Crea tu propio directorio de tap local y guarda el manifiesto de abajo en
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`. Este agente lo aporta el archivo que
creas; no se supone que exista en el tap integrado.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

El rol no tiene `[roles.model]`, así que la entrada `[taps]` de `privacy.toml` elige su modelo principal. `PRIVATE_WORKSPACE` es
una etiqueta no secreta que Octomind rellena al cargar el manifiesto.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. Ejecutar el agente asignado

Registra el directorio como tap local. `tutorial/private-notes` es solo un registro local en este ejemplo; no hace falta
repositorio remoto. Mira `/info` en la sesión resultante y haz `/exit` antes de seguir.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. Mantener el trabajo en la nube en una conversación pública nueva

Ejecuta el rol en la nube desde el directorio vacío `public`, con un proceso y sesión nuevos. La ruta absoluta de configuración sigue
apuntando a los ajustes de tu laboratorio. No reanudes una conversación privada con una anulación en la nube: su historial puede enviarse al
proveedor nuevo.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## Comprobar que funciona

Empieza una conversación local nueva e inspecciónala antes y después de una petición inofensiva:

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

Busca tu modelo `ollama:` elegido. En una segunda terminal, `ollama ps` debe mostrar el modelo cargado en tu servidor.
Comprueba que `settings/privacy.toml` asigne el mismo proveedor local al principal y a la compresión y desactive la entrada del plugin
`besydr`. `/info` informa del modelo principal de la sesión; no es una auditoría de cada petición interna ni prueba de cero
tráfico de red. Esta configuración
controla el enrutado de modelos, no los permisos de red del sistema operativo.

## Variaciones

- **Otro modelo instalado.** Cambia los nombres de modelo locales en los cuatro sitios de la superposición. Un cambio `-m` solo del principal
  no actualiza la compresión. Elige un modelo con las funciones y el tamaño de contexto que requiera tu trabajo.
- **Besydr con modelos locales.** Los modelos de Besydr se definen en su propio archivo de configuración, no en el de Octomind: `[model] name`
  y `[decision] model` (ver la [configuración de Besydr](https://besydr.com/docs/configuration)). Apunta ambos a modelos `ollama:`
  y ejecuta `besydr config`, que imprime los modelos que usará Besydr, antes de quitar la anulación `plugins`.
  Los ajustes de Octomind no controlan adónde envía texto Besydr.
- **Configuración solo privada.** Quita la declaración del rol `public_brief` y sus tablas anidadas para omitir el ejemplo
  en la nube. Deja el modelo de compresión en local.
- **Volver a los ajustes normales.** En un shell nuevo la ruta de configuración exportada no existe. En este, usa
  `unset OCTOMIND_CONFIG_PATH` antes de una ejecución nueva para restaurar la ubicación predeterminada.

## Solución de problemas

**La petición va a un endpoint en la nube.** Comprueba las asignaciones de `.env` de proyecto y de usuario, el
`OLLAMA_API_URL` completo y el mensaje de nube desactivada en el registro del servidor de Ollama. Reinícialo tras cambiar sus ajustes.

**Falta el modelo o falla durante una petición.** Compara su nombre exacto con `ollama ls`. La validación de la configuración no
carga pesos ni demuestra compatibilidad de API. Mira los registros de Ollama, la memoria disponible y las funciones de contexto
y salida estructurada admitidas por el modelo; las peticiones de compresión pueden necesitar más que completar texto básico.

**La asignación del tap parece ignorada.** Un modelo de rol explícito del manifiesto tiene prioridad sobre `[taps]`; `-m` tiene prioridad
sobre ambos. El manifiesto de ejemplo omite a propósito el modelo de rol. Mira el manifiesto en caché de la etiqueta si lo editaste
tras la primera ejecución, con el procedimiento de caché de la guía de taps.

**La primera respuesta local funciona pero las siguientes usan otro modelo.** Mira el nombre del modelo de compresión, las anulaciones de
rol, el directorio de configuración elegido y que la entrada del plugin `besydr` esté desactivada. Nunca uses `/model` para cambiar una
conversación privada a un proveedor en la nube. Empieza el trabajo público en una conversación nueva sin instrucciones ni archivos privados
en su contexto.

## Ver también

- [Proveedores](../usage/04-providers.es.md)
- [Configuración](../usage/03-configuration.es.md)
- [Roles](../usage/06-roles.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Compresión](../usage/08-compression.es.md)
- [Plugin Besydr](../usage/14-supervisor.es.md)
