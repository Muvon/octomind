# Proveedores de IA: enrutado multimodelo y modelos locales

Elige y autentica modelos con `provider:model`. Esta guía cubre el hub de Octomind, proveedores directos, endpoints
locales y modelos tras una CLI.

## Empieza con OctoHub

La configuración de fábrica usa por defecto el hub de Octomind (modelos `octohub:`). Lo más corto es ejecutar `octomind` en una terminal
y elegir el hub en la pantalla del primer arranque, o iniciar sesión directamente:

```bash
octomind login
octomind
```

`octomind login` inicia un flujo de autorización de dispositivo, muestra un código corto y abre una página de aprobación en el navegador. Tras
la aprobación, Octomind guarda `OCTOHUB_API_KEY` en `<data-dir>/config/.env` y la sesión de la cuenta en
`<data-dir>/config/auth.json`. No necesitas credenciales aparte para los modelos que uses a través del hub.

El modelo predeterminado es `octohub:auto`. Para usar en una sesión otro modelo que ofrezca el hub, pasa una anulación
de modelo explícita:

```bash
octomind run -m 'octohub:<model>'
```

Sustituye `<model>` por un nombre de modelo que ofrezca el hub. Octomind envía cualquier nombre no vacío, y el hub decide si tu
clave puede usar ese modelo.

Para usar otro despliegue de la pasarela OctoHub, define `OCTOHUB_API_URL` con su URL base y `OCTOHUB_API_KEY` con la
credencial que emita ese despliegue. Por ejemplo, si tu pasarela escucha en local en el puerto 8080:

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### Enrutado por propósito con `octohub:auto`

Octomind indica para qué es cada petición en la cabecera `X-Model-Purpose`, para que una pasarela pueda elegir un modelo para
`octohub:auto` según el propósito. Envía uno de dos valores:

| Propósito | Perfil de Octomind |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

La configuración de fábrica usa `octohub:auto` para ambos. Son ediciones de perfiles existentes, no una configuración
de sustitución completa; conserva sus demás campos:

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

La cabecera reserva además el valor `supervisor`, que Octomind ya no envía: ese trabajo lo hace ahora el plugin Besydr,
con sus propias peticiones y ajustes. La pasarela controla el enrutado y
la disponibilidad de modelos; Octomind no implementa su política de enrutado.

## Usa tus propias claves

Puedes saltarte el hub. Lo más corto es la configuración interactiva:

```bash
octomind configure
```

Elige tu proveedor, introduce la clave cuando la pida (entrada oculta) y elige el modelo principal. Después la configuración pregunta si
la compresión debe usar el mismo modelo; responde `n` para elegirle uno más barato. La clave se guarda en el
`<data-dir>/config/.env` de usuario (permisos solo del propietario en Unix), nunca en `config.toml`. La misma pantalla
aparece en el primer arranque interactivo de `octomind` cuando aún no hay configuración.

Besydr, el programa que revisa el trabajo del agente, usa dos modelos propios, `octohub:auto` por defecto, que necesitan el hub. Por eso, cuando Besydr está instalado, la configuración pregunta `Set up Besydr's models now? [y/N]` después de que elijas tu proveedor; `y` abre `besydr configure`.

Para configurarlo a mano, exporta tu credencial. Por ejemplo, para OpenAI:

```bash
export OPENAI_API_KEY="your_key"
```

Sustituye `your_key` por tu credencial. En la configuración generada, cambia `name` en los dos perfiles existentes
conservando sus demás ajustes. Anular solo el modelo principal deja el perfil de compresión de fábrica en el hub de Octomind:

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

Después valida y arranca una sesión:

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

Usa un modelo al que tenga acceso tu cuenta del proveedor. Un modelo de rol explícito puede sustituir el principal; revisa
[Roles](06-roles.es.md) si aparece otro modelo.

### Precedencia de archivos de entorno

Los clientes de proveedor leen las credenciales del entorno. `octomind config --api-key` se niega a guardar una clave; pon
las credenciales en el entorno o en un archivo `.env`, o deja que `octomind configure` escriba el `.env` de usuario.

Octomind carga las credenciales de tres fuentes, y las posteriores sustituyen a las anteriores:

1. Entorno del proceso
2. `<data-dir>/config/.env` de usuario
3. `./.env` local del proyecto

Un `.env` de proyecto puede elegir credenciales distintas de las del archivo de usuario. Por ejemplo, pon esta línea en `.env`, con tu
clave real, y deja el archivo fuera del control de versiones:

```bash
OPENAI_API_KEY="your_key"
```

Quita las asignaciones obsoletas de archivos posteriores si quieres que un valor exportado surta efecto. El trato de los valores vacíos varía según
el proveedor; no uses una asignación en blanco como respaldo de credencial. `OCTOMIND_CONFIG_PATH` no cambia el directorio de
credenciales de usuario.

## URL de endpoints locales

En `octomind configure`, elige `local` para cualquier servidor de modelos en este equipo. La fila `ollama` es Ollama Cloud.

`local:` usa por defecto `http://localhost:11434/v1/chat/completions`. `ollama:` usa por defecto
`https://ollama.com/v1/chat/completions`, así que define un endpoint explícito para usar un servidor Ollama local:

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

Requiere que ese modelo esté disponible en tu servidor en marcha. Configura también la compresión si todas las peticiones
al modelo deben quedarse en local; un plugin como Besydr tiene sus propios ajustes de modelo. Usa la ruta completa del endpoint en `LOCAL_API_URL` y `OLLAMA_API_URL`; `OCTOHUB_API_URL` recibe
una URL base. El adaptador `openai:` usa la API Responses; usa `local:` para un endpoint local compatible con Chat Completions.

## Modelos locales respaldados por una CLI

El metaproveedor especial `cli` ejecuta una CLI de agente local y omite la validación de credenciales del proveedor. Su formato es
`cli:<backend>/<model>`:

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

Elige un modelo que acepte el backend instalado y edita la tabla `[model]` existente. El backend
debe instalarse y autenticarse aparte. Los adaptadores conocidos son `codex`, `claude`, `cursor` y `gemini`; los demás
nombres usan el adaptador genérico. El ejecutable es por defecto el nombre del backend, salvo Cursor, que usa
`cursor-agent`.

| Patrón de variable | Efecto |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | Nombre o ruta del ejecutable; el nombre del backend va en mayúsculas en la variable |
| `CLI_<BACKEND>_EXTRA_ARGS` | Argumentos extra separados por espacios, sin análisis de comillas del shell |
| `CLI_<BACKEND>_MODEL_FLAG` | Sustituye la opción de modelo del adaptador |
| `CLI_<BACKEND>_PROMPT_FLAG` | Sustituye la opción de prompt del adaptador |

El backend de Codex acepta además estas variables de compatibilidad:

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` y `CLI_CODEX_REASONING_EFFORT` tienen prioridad sobre sus alias `CODEX_`. La compresión
sigue necesitando su propio proveedor funcionando.

## Cambiar de modelo

Anula solo la invocación actual:

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

Cambia la sesión activa:

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

O edita `[model].name` para el valor persistente. Los perfiles de rol y compresión pueden sustituir el perfil
principal como se describe en [Configuración](03-configuration.es.md#perfiles-de-modelo-y-propósitos).

## Diagnosticar la configuración del proveedor

Inspecciona los ajustes cargados y haz una pequeña petición al proveedor:

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` informa el inicio de sesión de Octomind aparte de una clave de pasarela exportada a mano. Sus filas de credenciales están
incompletas e incluyen nombres antiguos de variables de Google/AWS; usa la referencia de proveedores de abajo para las entradas reales. La validación
de configuración comprueba la configuración y los nombres de modelo, no la autenticación remota ni el acceso de la cuenta.

Fallos habituales:

- `Invalid model format`: incluye las dos partes de `provider:model`.
- `Unsupported provider`: usa un prefijo de la referencia de proveedores de abajo.
- Faltan credenciales: define las variables del prefijo elegido o ejecuta `octomind login` para el hub de Octomind, el predeterminado.
- El hub de Octomind rechaza tu clave: fuerza un nuevo acceso para sustituir la credencial guardada en la máquina:

```bash
octomind login --force
```

## Referencia de proveedores

La tabla refleja `octolib` 0.62.3, fijado en `Cargo.lock`. Las variables de endpoint son anulaciones opcionales.

| Proveedor | Prefijo | Variables de credencial y enrutado | Anulación de endpoint |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | Inicia sesión con `octomind login chatgpt`; usa tu plan de ChatGPT | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` o `GOOGLE_APPLICATION_CREDENTIALS`; opcionales `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`; opcional `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` y `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` o `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`; opcional `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`, con respaldo en `MODEL_API_KEY` si falta | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | `OCTOHUB_API_KEY` cuando se requiera | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` es opcional | `OLLAMA_API_URL` |
| Endpoint local compatible con OpenAI | `local` | `LOCAL_API_KEY` es opcional | `LOCAL_API_URL` |

La fábrica de proveedores actual no acepta el prefijo histórico `google:`; usa `google-vertex:` o
`google-studio:`. El prefijo `kimi:` es un alias de `moonshot:` y usa `MOONSHOT_API_KEY`.

Para otro prefijo, sigue el mismo procedimiento de exportar y perfil con la variable y el modelo correspondientes.
La atribución de OpenRouter usa por defecto `Octomind` y `https://octomind.run` solo cuando faltan las variables:

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## Ver también

- [Configuración](03-configuration.es.md): perfiles de modelo y precedencia
- [Variables de entorno](../reference/04-environment-variables.es.md): referencia más amplia de variables de ejecución
- [Compresión](08-compression.es.md): comportamiento del perfil de compresión
