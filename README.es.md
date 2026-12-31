<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind, el agente de programación con IA de código abierto" />
  </a>

  <h3>El agente de programación con IA de código abierto que gasta menos tokens.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Sitio web](https://octomind.run) · [Documentación](https://octomind.run/docs/) · [Registro de taps](https://github.com/muvon/octomind-tap) · [Benchmarks](#benchmarks) · [Incidencias](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind lee y edita tu código, y ejecuta comandos y pruebas, en tu terminal o en CI. Con el mismo modelo, gpt-6.3-astra, usó 1.6M de tokens por tarea resuelta. Codex CLI usó 2.9M, Pi 3.1M y [Freehand](https://github.com/microsoft/FreeHand), el agente de Microsoft con una sola herramienta, 1.7M. Cada uno resolvió entre 53 y 56 de 65 ejecuciones sueltas, en las que el agente recibe una única petición. Octomind es nuestro y la prueba la hicimos nosotros, y [todas las rondas están publicadas](#octomind-frente-a-codex-cli-freehand-y-pi-con-el-mismo-modelo).

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind frente a Codex CLI, Freehand y Pi con el mismo modelo, suite GOLD de octobench, 5 rondas por cliente. gpt-6.1-sol: tareas sueltas resueltas 38 de 65 en ambos, tokens por resolución 3.4M en Codex CLI y 2.2M en Octomind, costo por resolución $0.59 y $0.45. gpt-6.2-astra: resueltas 56 de 65 en Codex CLI y 53 de 65 en Octomind, tokens por resolución 3.0M y 1.5M, costo por resolución $1.85 y $1.15. gpt-6.3-astra: resueltas 54 de 65 en Freehand y en Octomind, tokens por resolución 1.7M en Freehand y 1.6M en Octomind, costo por resolución $1.44 y $1.36. Pi resolvió 56 de 65 y Codex CLI 53 de 65, tokens por resolución 3.1M y 2.9M, costo por resolución $1.88 y $1.81">
    </picture>
  </a>
</p>

El gráfico muestra los tres modelos que probamos. Octomind usó aproximadamente un tercio menos de tokens por resolución que Codex CLI con gpt-6.1-sol, y aproximadamente la mitad con gpt-6.2-astra. Las diferencias en tareas resueltas son demasiado pequeñas para declarar un ganador.

Octomind interviene en tres momentos:

- **El contexto se llena.** Los mensajes antiguos se sustituyen por un resumen, y el agente puede recuperar los originales palabra por palabra. [Compresión](doc/usage/08-compression.es.md)
- **Un comando incumple tus reglas.** Octomind lo bloquea antes de que se ejecute. Las reglas las escribes tú en un archivo, y no hay ninguna hasta que lo hagas. [Guardrails](#guardrails-reglas-en-un-archivo)
- **Un «listo» que no lo está.** [Besydr](#besydr), un plugin que viene con la configuración por defecto, contrasta el trabajo con tu petición y devuelve al agente si falta algo. Es de código cerrado y por ahora gratis.

Úsalo con tu plan de ChatGPT, con una clave de API de OpenAI, Anthropic, OpenRouter, DeepSeek u otro proveedor, o con un modelo en tu propia máquina. Octomind en sí es de código abierto bajo Apache 2.0.

## Inicio rápido

**1. Instala** (macOS en Apple Silicon, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Para Windows, Homebrew y otras opciones, consulta [Instalación](#instalación).

**2. Elige de dónde vienen los modelos.** Arranca octomind una vez en una terminal:

```bash
octomind
```

Antes de escribir una configuración, la primera ejecución interactiva pregunta de dónde obtener los modelos:

- **Octomind hub** (recomendado): nuestro servicio de modelos de pago. Un solo inicio de sesión en el navegador, `auto` elige un modelo para cada trabajo y se paga con créditos que compras.
- **Tu propio proveedor**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud y todos los demás proveedores que admite octomind. Octomind pide la clave con entrada oculta, la guarda en su propio `.env` (que solo tú puedes leer) y lista los modelos del proveedor para que elijas. Un mismo modelo puede servir al agente principal y a la compresión, o puedes elegir cada uno.
- **Tu plan de ChatGPT**: elige `chatgpt` e inicia sesión en el navegador. No necesita clave de API.
- **En este equipo**: elige `local` para cualquier servidor de modelos que ejecutes. No necesita clave y lista los modelos que tiene ese servidor. La dirección por defecto es `localhost:11434`, la que usa Ollama; define `LOCAL_API_URL` para otro servidor.
- **Omitir**: conserva los valores incluidos (`octohub:auto`).

Ejecuta `octomind configure` para cambiarlo más adelante. Los scripts, la entrada por tubería y las ejecuciones con `--format` nunca ven esta pregunta; usan la configuración por defecto. [Besydr](#besydr), el programa que revisa el trabajo del agente, usa dos modelos propios. Los dos son `octohub:auto` por defecto, que requiere iniciar sesión en el hub. Si eliges tu propio proveedor, ejecuta `octomind configure` de nuevo después de tu primera sesión: para entonces Octomind ya habrá descargado Besydr, y el asistente ofrece configurar sus modelos.

**3. Ejecuta un agente** en tu proyecto:

```bash
cd ~/your/project
octomind run developer
```

Ya estás en una sesión con el agente `developer`. Escribe lo que quieres que haga. Lee tu código y ejecuta comandos sin preguntar antes. La primera vez que ejecutas un agente, puede instalar sus herramientas y pedir credenciales. La interfaz es un simple prompt de línea con salida en Markdown, así que también funciona por SSH, en `tmux` y en los logs de CI.

> `developer` viene de [`muvon/tap`](https://github.com/muvon/octomind-tap), el tap por defecto (un repositorio git compartido de agentes), no de tu configuración local. Sin un nombre, `octomind run` inicia el `default` de tu configuración: `assistant`, un asistente general. Un rol de tu configuración con el mismo nombre que un agente del tap tiene prioridad sobre ese agente.

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind arregla el error de rangos anidados, pasa las siete pruebas y deja el archivo de pruebas sin cambios">
  </a>
</p>

La [demo grabada de corrección de un error](examples/fix-a-bug): dos pruebas que fallan, un arreglo del agente y una nueva ejecución independiente de las pruebas.

## Valores por defecto que conviene conocer

- **No pregunta antes de ejecutar un comando.** Hasta que escribas [reglas](#guardrails-reglas-en-un-archivo), un agente puede hacer todo lo que sus herramientas permitan. En macOS y Linux, `--sandbox` bloquea las escrituras fuera de tu proyecto, salvo en unas pocas rutas como `~/.local/share` y las carpetas temporales. En Linux necesita un kernel con Landlock (5.13 o posterior); sin él, no se bloquea nada. El sandbox no bloquea el acceso a la red ni la mayor parte de las lecturas. `--readonly` inicia un agente que solo puede usar herramientas marcadas como de solo lectura.
- **No hay límite de gasto hasta que definas uno.** `max_request_spending_threshold` limita una petición y `max_session_spending_threshold` limita la sesión completa, ambos en dólares estadounidenses. Al llegar al límite de la petición, la petición se detiene. Al llegar al límite de la sesión, una sesión en terminal pregunta si debe continuar. Una ejecución no interactiva se detiene con código de salida 75 en cualquiera de los dos límites.
- **Una parte es de código cerrado.** Octomind descarga [Besydr](#besydr) en el primer uso. Pon `enabled = false` en su entrada de la configuración para funcionar sin él.
- **Los informes de uso están activados.** Nunca incluyen tu código ni tus prompts. [Qué se envía y cómo desactivarlo](#telemetría).

## Cómo funciona

El diagrama sigue un turno, desde tu mensaje hasta la respuesta: qué llega a ver el modelo, cómo ejecuta herramientas, cuándo puede terminar el turno y qué recuerda la siguiente sesión. Octomind, a la izquierda, ejecuta el bucle. [Besydr](https://besydr.com), a la derecha, es consultado en cinco puntos de él.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Dos carriles. Octomind (código abierto) ejecuta el bucle del agente: prompt, ensamblado del contexto (AGENTS.md y habilidades, compresión), modelo, bucle de herramientas (guardas, herramientas MCP, hooks, parada por repetición), fin del turno, validadores, respuesta. Besydr (código cerrado, gratis con Octomind, besydr.com) responde a cinco eventos de ese bucle: en cada prompt añade las lecciones que coinciden y las reglas permanentes, antes de las herramientas puede rechazar una llamada, después de las herramientas condensa resultados grandes y añade notas sobre el bucle, cuando el modelo dice que ha terminado ejecuta la comprobación de finalización, y con /done o al salir aprende lecciones que las sesiones posteriores recuerdan">
</picture>

- **Lo que ve el modelo** se construye una vez por cada mensaje del usuario, no en cada ronda de herramientas: `AGENTS.md`, las habilidades cuyas reglas coinciden con el prompt (carpetas `SKILL.md` estándar) y los paquetes de herramientas que esas habilidades necesitan (arrancan sus propios servidores MCP bajo demanda). Besydr añade las pocas lecciones pasadas que coinciden y tus reglas permanentes. [Habilidades](doc/usage/15-skills.es.md) · [Aprendizaje](doc/usage/13-learning.es.md)
- **La compresión** sustituye los turnos antiguos por un resumen cuando la conversación se alarga, y conserva la tarea y tus últimos mensajes. Los mensajes originales se quedan en el historial archivado de la sesión, y el resumen dice de qué bloque de ese historial salió cada parte. El agente puede recuperar cualquier bloque palabra por palabra con la herramienta `recall`. Llega como un resultado de herramienta normal, así que los mensajes anteriores no cambian y la caché de prompts sigue siendo válida. [Compresión](doc/usage/08-compression.es.md)
- **Las guardas, los hooks y los validadores** son reglas en `.agents/guardrails.toml` y los scripts que estas invocan. Ningún modelo decide si se aplican, y se ejecutan antes que las comprobaciones de Besydr. [Guardrails](doc/usage/18-guardrails.es.md)
- **Las rondas de herramientas repetidas** terminan el turno con un aviso cuando se han ejecutado `max_identical_rounds` (por defecto 10) rondas idénticas seguidas. Octomind lo hace por sí mismo, con o sin Besydr.

### Besydr

[Besydr](https://besydr.com) planifica el trabajo, lo revisa y aprende de él. Es un programa aparte, de código cerrado, y por ahora es gratis con Octomind. Octomind es de código abierto (Apache 2.0) y ejecuta el bucle del agente, las herramientas y los guardrails.

Octomind ejecuta Besydr como plugin. En puntos fijos del bucle, Octomind le envía un evento, espera la respuesta y la aplica:

| Cuándo | Qué hace Besydr |
|---|---|
| En cada prompt | Añade a lo que ve el modelo las pocas lecciones pasadas que coinciden y tus reglas permanentes |
| Antes de las llamadas a herramientas | Revisa la ronda de llamadas y rechaza una solo cuando confirma un conflicto |
| Después de las llamadas a herramientas | Recorta un resultado demasiado grande a las líneas que la tarea necesita, y añade una nota cuando las rondas se repiten o no aportan nada nuevo |
| El modelo dice que ha terminado | Comprueba el trabajo contra una lista creada a partir de tu petición; si faltan cosas, devuelve al agente al trabajo |
| `/done` o fin de sesión | Extrae lecciones de la sesión con tus propias palabras; las sesiones posteriores recuerdan las que coinciden |

Besydr también crea y avanza el plan que muestra `/plan`. Una configuración nueva incluye Besydr, y Octomind lo descarga en el primer uso; un solo servidor Besydr atiende después todas tus sesiones. Usa dos modelos propios, `octohub:auto` por defecto, que requieren sesión en el hub; si eliges tu propio proveedor, `octomind configure` ofrece configurarlos. Pon `enabled = false` en su entrada para ejecutar un bucle de agente simple sin él. [Cómo ejecuta Octomind Besydr](doc/usage/14-supervisor.es.md) · [Protocolo de plugins](doc/integration/05-plugins.es.md) · [Aprendizaje](doc/usage/13-learning.es.md) · [Documentación de Besydr](https://besydr.com/docs)

## Guardrails: reglas en un archivo

Pon un `.agents/guardrails.toml` en tu repositorio y Octomind aplica sus reglas a cada sesión que inicies ahí. No hay código que compilar ni plugin que instalar. Nadie tiene que hacer clic en nada, así que las reglas también funcionan en CI, en un daemon y en ejecuciones programadas.

```toml
# Bloquea un tipo de comando antes de que se ejecute
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Bloquea un push hasta que el agente haya ejecutado git status en esta sesión
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Ejecuta git status y revisa los cambios antes de hacer push."
```

| Capa | Cuándo se ejecuta | Qué hace |
|---|---|---|
| **Guardas** | Antes de una llamada a herramienta | Bloquean una llamada según su capacidad (el tipo de herramienta, como `shell`), sus argumentos (regex) y lo que ya se ejecutó en la sesión. El agente recibe tu mensaje en lugar de un resultado. |
| **Hooks** | Después del resultado de una herramienta | Ejecutan tu script. Si sale con un código distinto de cero, el agente recibe su stdout como mensaje y puede corregir un error de lint o de formato en el mismo turno. |
| **Validadores** | Después de un turno | Ejecutan tu script cuando el agente termina. Si sale con un código distinto de cero, el agente recibe su stdout y empieza otro turno, así que nadie tiene que aprobar el cambio a mano. |

Si conoces los hooks de Claude Code: una guarda es una denegación `PreToolUse` escrita en TOML, sin script. Los hooks de esta tabla equivalen a `PostToolUse`, y los validadores, a `Stop`.

Ejemplos de scripts de hooks y validadores: [guía de guardrails](doc/usage/18-guardrails.es.md).

## Dónde se ejecuta

Hay cinco formas de iniciarlo. Tus roles, herramientas y guardrails funcionan igual en todas.

| Interfaz | Úsala para | Documentación |
|---|---|---|
| CLI interactiva | Trabajo diario, cualquier ámbito | [Sesiones](doc/usage/05-sessions.es.md) |
| No interactiva (`--format plain` / `jsonl`) | CI, scripts, tareas programadas | [Referencia de la CLI](doc/reference/01-cli-reference.es.md) |
| Daemon + `send` | Agentes en segundo plano, monitorización continua | [Daemon y hooks](doc/integration/03-daemon-and-hooks.es.md) |
| WebSocket (`octomind server`) | Plugins de IDE, paneles, integraciones | [Servidor WebSocket](doc/integration/01-websocket-server.es.md) |
| ACP (`octomind acp`) | El agente dentro de Zed, JetBrains, VS Code, Neovim o cualquier editor con ACP | [Protocolo ACP](doc/integration/02-acp-protocol.es.md) |

```bash
# Interactivo
octomind run developer

# No interactivo: CI, scripts, automatización
echo "Explain the auth module" | octomind run developer --format plain

# Daemon: mantenlo vivo y háblale desde otra terminal
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

¿Necesitas resultados legibles por máquina? Pasa `--schema schema.json` para restringir la respuesta final a un JSON Schema (requiere un modelo con soporte de salida estructurada). Consulta [Salida estructurada](doc/usage/11-structured-output.es.md).

## Funciones

| Función | Qué obtienes | Más información |
|---|---|---|
| **Agentes y taps** | Agentes empaquetados con modelo, prompt, servidores MCP y permisos; instalan las dependencias de sus herramientas en el primer uso | [Sistema de taps](doc/integration/04-tap-system.es.md) |
| **Modelos** | El Octomind hub, tu plan de ChatGPT, tu propia clave de API o un modelo local; si quieres, uno distinto para cada rol | [Proveedores y modelos](doc/usage/04-providers.es.md) |
| **Roles** | Modelo, prompt de sistema y herramientas por rol | [Roles](doc/usage/06-roles.es.md) |
| **Workflows** | Flujos de varios pasos, cada uno con su modelo y conjunto de herramientas | [Workflows](doc/usage/09-workflows.es.md) |
| **Cliente MCP** | Servidores stdio y Streamable HTTP, con OAuth; activa o desactiva servidores a mitad de sesión | [Herramientas MCP](doc/usage/07-mcp-tools.es.md) |
| **Agent Skills** | Habilidades `SKILL.md` estándar del espacio de nombres del tap de la sesión, del `.agents/skills/` del proyecto y de `~/.agents/skills/`, en ese orden. Se activan bajo demanda, así que tu contexto se mantiene pequeño | [Habilidades](doc/usage/15-skills.es.md) |
| **Herramientas locales del proyecto** | Los scripts ejecutables en `.agents/tools/` se registran automáticamente como herramientas | [Herramientas locales](doc/usage/17-local-tools.es.md) |
| **Plugins y `AGENTS.md`** | Plugins de agente (`plugin.json` + habilidades + `mcp.json`) desde taps, `.agents/plugins/` o `~/.config/agents/plugins/`; el `AGENTS.md` del proyecto se carga al iniciar la sesión | [Configuración](doc/usage/03-configuration.es.md) |
| **Besydr** | Planifica el trabajo, comprueba que está terminado, acorta las salidas largas de herramientas y guarda lecciones por proyecto y rol | [Besydr](#besydr) |
| **Sandbox** | `--sandbox` bloquea las escrituras fuera del directorio de trabajo, salvo en unas pocas rutas como `~/.local/share` y las carpetas temporales. Usa Landlock (Linux) o Seatbelt (macOS), y lo heredan cada shell, servidor MCP y subagente | [Referencia de configuración](doc/reference/03-config-reference.es.md) |
| **Eficiencia de tokens** | Costos calculados con los precios de la caché de prompts, y compresión que se ejecuta cuando debería ahorrar más de lo que cuesta | [Eficiencia de tokens](doc/usage/16-token-efficiency.es.md) |

### Agentes

Un agente es un solo archivo, `agents/<name>/default.toml`. Contiene el prompt, el modelo, los servidores MCP y los permisos de herramientas, y no escribes código. El conocimiento especializado viene de las habilidades, que se cargan cuando tu petición coincide con ellas. Los agentes se comparten mediante un [tap](doc/integration/04-tap-system.es.md), un repositorio git que otras personas pueden añadir. Un tap privado puede añadir tus propias variantes de un agente, como `acme:reviewer`.

```bash
octomind run developer            # trabajo de ingeniería
octomind run doctor               # preguntas de salud
octomind run lawyer               # preguntas legales; los procedimientos de cada jurisdicción son habilidades
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # precarga una habilidad especializada
octomind run developer --readonly # solo pueden ejecutarse las herramientas marcadas como de solo lectura
```

Al ejecutar un agente, se descarga su archivo del tap, se instalan los programas que necesita, se recogen sus credenciales, se arrancan los servidores MCP adecuados y se abre la sesión.

Crea y registra el tuyo:

```bash
octomind tap init yourteam/my-tap   # genera la estructura, valida, hace git init y registra en local
octomind tap yourteam/my-tap        # en otra máquina, después de publicarlo en GitHub
```

El prefijo `octomind-` se añade automáticamente: `yourteam/my-tap` corresponde al repositorio
`yourteam/octomind-my-tap`.

## Benchmarks

Medidos en [octobench](https://github.com/Muvon/octobench), un benchmark construido con pull requests fusionadas en proyectos de código abierto. Cada agente trabaja en el repositorio anterior al arreglo; las pruebas reservadas del arreglo fusionado deciden si pasa o falla. Son resultados publicados, no una medición de este checkout.

### Octomind frente a Codex CLI, Freehand y Pi con el mismo modelo

La suite GOLD de octobench consta de 13 tareas sueltas y dos secuencias de 15 turnos que desbordan la ventana de contexto del modelo. Para cada modelo, Octomind y otro cliente ejecutaron la suite cinco veces con el mismo esfuerzo de razonamiento y la misma ventana de contexto, entre el 8 de noviembre y el 27 de diciembre de 2026. Pi y Codex CLI también ejecutaron la suite cinco veces con gpt-6.3-astra, entre el 23 y el 27 de diciembre. Una resolución es una tarea suelta superada o un turno de secuencia superado.

| Modelo | Cliente | Tareas sueltas resueltas | Turnos de secuencia superados | Tokens por resolución | Costo por resolución |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |
| | Freehand | 54/65 | 140/140 | 1.7M | $1.44 |
| | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Octomind | 54/65 | 140/140 | 1.6M | $1.36 |

- **Las mismas resoluciones, menos tokens que Codex CLI.** Con gpt-6.1-sol ambos clientes resolvieron 38 de 65 tareas sueltas y los 140 turnos de secuencia puntuados. Una ronda usó 76.6M tokens con Octomind y 122.4M con Codex CLI.
- **La diferencia de resoluciones con gpt-6.2-astra no es clara.** Codex CLI resolvió 56 tareas sueltas y Octomind 53; la prueba pareada de octobench da p=0.45. Una ronda usó 54.5M tokens con Octomind y 114.8M con Codex CLI.
- **Cerca de Freehand con gpt-6.3-astra.** Ambos resolvieron 54 de 65 tareas sueltas y superaron los 140 turnos de secuencia puntuados. Una ronda costó $52.78 con Octomind y $55.94 con Freehand: los tokens totales fueron parecidos, pero Freehand pagó el precio de entrada completo por más de ellos y escribió más salida ([por qué difiere el costo](https://octomind.run/blog/octomind-vs-freehand)).
- **Octomind usó menos tokens en la secuencia más larga, Freehand en la mayoría de los demás elementos.** La secuencia de DuckDB consumió una mediana de 16.3M tokens con Octomind y 29.9M con Freehand. Freehand usó menos tokens en la secuencia de ESLint (2.2M frente a 6.4M) y en 12 de las 13 tareas sueltas. Elemento por elemento, en el trabajo que ambos resolvieron, Freehand también fue más barato (índice de costo relativo 0.80 frente a 1.11), y sus rondas usaron menos tiempo de agente (2.8 horas frente a 3.6).
- **Pi y Codex CLI usaron más tokens con gpt-6.3-astra.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) resolvió 56 de 65 tareas sueltas y Codex CLI 53, una diferencia que no es clara; ambos superaron los 140 turnos de secuencia puntuados. Una ronda usó 120.9M tokens con Pi y 110.8M con Codex CLI, casi todos lecturas de caché, y tomó 4.3 y 3.1 horas de tiempo de agente. Una ronda usó 63.9M tokens con Octomind y 64.6M con Freehand.
- **Todas las rondas están publicadas.** Hojas de resultados: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra). Registros por ronda: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md). Cómo se eligió la suite: [GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md).

### Cuatro agentes en 25 tareas

La ejecución del 30 de julio de 2026: **25 tareas extraídas de pull requests fusionadas** en Python, PHP, Rust, C++ y JavaScript, cuatro agentes. Claude Code, Codex y opencode corrieron sin ajustes. Octomind corrió con una configuración ajustada para glm-5.2 y en una compilación con una comprobación adicional que hace volver al agente cuando se detiene demasiado pronto.

| | resueltas | juez Σ / 2500 | costo | tiempo total |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **El arnés importa.** opencode usó el mismo modelo y endpoint; octomind resolvió 24 frente a 19 con aproximadamente la mitad del costo. Esto compara arneses completos, incluida la configuración ajustada de octomind, no funciones sueltas.
- **Sin caché de prompts para glm-5.2.** Pagó el precio de entrada completo, mientras Opus facturó ~97% de sus relecturas de contexto a tarifa de caché. Aun así, octomind superó a claude code en resoluciones, costo y tiempo total. codex fue más barato y rápido, y resolvió menos tareas.
- **Reproducible.** Tabla por caso, artefactos y guía de reproducción: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Contexto: [entrada del blog](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Instalación

| Método | Comando |
|---|---|
| **Script de instalación** (recomendado) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Script de instalación** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket` y después `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **Desde el código fuente** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

El script de instalación detecta tu sistema operativo y arquitectura (Linux en x86_64/aarch64, macOS en Apple Silicon) e instala en `~/.local/bin/`. Pasa `--install-dir <DIR>` o define `OCTOMIND_INSTALL_DIR` para cambiarlo. En Windows (x86_64/aarch64), `install.ps1` instala en `%LOCALAPPDATA%\octomind\bin` y lo añade a tu `PATH` de usuario; también respeta `OCTOMIND_INSTALL_DIR` y `OCTOMIND_VERSION`. `install.sh` sigue funcionando desde Git Bash o MSYS2.

**¿Comando no encontrado?** Añade el directorio de instalación a tu `PATH`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Compilar desde el código fuente requiere `protoc`; consulta [Compilar desde el código fuente](doc/dev/01-building-from-source.es.md) para los requisitos de cada sistema operativo.

Verifica:

```bash
octomind --version
octomind config      # genera la configuración por defecto
octomind run         # inicia tu primera sesión
```

Autocompletado de shell: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Acceso a modelos

Ejecuta `octomind configure` en cualquier momento para cambiar entre el hub y tu propio proveedor. Solo cambia los dos nombres de modelo (principal y compresión) y conserva el resto de tu configuración y sus comentarios. Si eliges tu propio proveedor y Besydr está instalado, también ofrece configurar los dos modelos de Besydr.

**Octomind hub**: elige el hub en `octomind configure`, o ejecuta `octomind login` (confirmas un código en el navegador, como con `gh auth login`). De las dos formas, la clave del hub se guarda en tu máquina. La configuración por defecto ya usa `octohub:auto`. [Más información](https://octomind.run/hub).

**Plan de ChatGPT**: elige `chatgpt` en `octomind configure` e inicia sesión en el navegador. A partir de ahí, Octomind usa tu plan en lugar de una clave de API.

**Usa tu propia clave**: elige tu proveedor en `octomind configure`. Para configurarlo a mano, define la variable de entorno del proveedor (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) y pon los modelos de ese proveedor en la configuración. El modelo de compresión también usa `octohub:auto` por defecto, así que cambia ambos:

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

Detalles de proveedores y ajustes por rol: [Proveedores y modelos](doc/usage/04-providers.es.md).

## Configuración

La configuración está en `~/.local/share/octomind/config/config.toml` en macOS y Linux, y en `%LOCALAPPDATA%/octomind/config/` en Windows. Define `OCTOMIND_DATA_DIR` para cambiar la raíz de datos.

```bash
octomind config --show       # ver la configuración actual
octomind config --validate   # validar la configuración
```

Sobrescribe cualquier valor para una sola ejecución con `-c`:

```bash
octomind run -c max_identical_rounds=0
```

En Unix, confirma que el proceso en ejecución es Octomind 0.80.2 o posterior; las versiones anteriores pueden terminar al recibir SIGHUP.
Después envía `kill -HUP <pid>` a un `octomind run`, `octomind acp` u `octomind server` en ejecución para
[recargar la configuración sin reiniciar](doc/usage/03-configuration.es.md#recargar-un-proceso-en-marcha-unix).

Referencia completa: [Referencia de configuración](doc/reference/03-config-reference.es.md) · [Variables de entorno](doc/reference/04-environment-variables.es.md).

### Comandos de sesión

| Comando | Descripción |
|---|---|
| `/help` | Muestra todos los comandos |
| `/info` | Uso de tokens y costos |
| `/model anthropic:claude-sonnet-5-5` | Cambia de modelo a mitad de sesión |
| `/role developer` | Cambia a un rol configurado o a un agente de un tap |
| `/new Review auth` | Inicia una sesión nueva (título opcional) |
| `/done` | Fuerza la compresión del contexto (con el plugin Besydr, también inicia la extracción de lecciones) |
| `/exit` | Sale de la sesión |

Lista completa: [Comandos de sesión](doc/reference/02-session-commands.es.md).

### Telemetría

Octomind envía informes de uso: qué comandos, herramientas y modelos se usan, además de tiempos, recuentos de tokens, tipos de error y el archivo y la línea de código de Octomind donde se produjo un panic. Los informes son anónimos, salvo que hayas iniciado sesión en el Octomind hub; en ese caso quedan vinculados a tu cuenta. Nunca incluyen tu código, prompts, rutas de archivos, argumentos de herramientas ni valores de entorno. La primera ejecución en una terminal avisa una vez de que la telemetría está activada, y `OCTOMIND_TELEMETRY=log` imprime el contenido en lugar de enviarlo. Puedes desactivarla de tres formas:

```bash
export DO_NOT_TRACK=1          # el estándar común entre herramientas, se respeta primero
export OCTOMIND_TELEMETRY=0    # para los siguientes comandos en este shell
# o define `telemetry = false` en config.toml
```

Lista exacta de campos: [Telemetría](doc/reference/04-environment-variables.es.md#telemetría).

## Documentación

| Empieza aquí | Profundiza | Integra | Referencia |
|---|---|---|---|
| [Instalación](doc/usage/01-installation.es.md) | [Roles](doc/usage/06-roles.es.md) | [Servidor WebSocket](doc/integration/01-websocket-server.es.md) | [CLI](doc/reference/01-cli-reference.es.md) |
| [Inicio rápido](doc/usage/02-quickstart.es.md) | [Workflows](doc/usage/09-workflows.es.md) | [Protocolo ACP](doc/integration/02-acp-protocol.es.md) | [Configuración](doc/reference/03-config-reference.es.md) |
| [Configuración](doc/usage/03-configuration.es.md) | [Compresión](doc/usage/08-compression.es.md) | [Daemon y hooks](doc/integration/03-daemon-and-hooks.es.md) | [Comandos de sesión](doc/reference/02-session-commands.es.md) |
| [Proveedores y modelos](doc/usage/04-providers.es.md) | [Guardrails](doc/usage/18-guardrails.es.md) | [Integración con editores](doc/usage/12-editor-integration.es.md) | [Variables de entorno](doc/reference/04-environment-variables.es.md) |

Índice completo: [doc/README.md](doc/README.es.md) · En línea: [octomind.run/docs](https://octomind.run/docs/).

## Cómo contribuir

Lo que más ayuda son **agentes y habilidades**. Un cardiólogo podría publicar la habilidad `doctor-medication-info`, un abogado fiscalista `lawyer-us-law`, un investigador de seguridad `security-code-review`. Basta un archivo `SKILL.md`, y todas las personas con ese problema tienen un agente que conoce la materia.

- [Cómo escribir un agente de tap](https://github.com/muvon/octomind-tap)
- [Incidencias abiertas](https://github.com/Muvon/octomind/issues/171)

Las contribuciones de código también son bienvenidas. Configura los hooks y ejecuta la validación antes de hacer push:

```bash
pip install pre-commit && pre-commit install
make dev    # comprobación de formato, check, Clippy con 4 conjuntos de features, pruebas de depuración
```

Los commits siguen [Conventional Commits](https://www.conventionalcommits.org). Guía completa, visión de la arquitectura y convenciones de código: [CONTRIBUTING.md](CONTRIBUTING.md) · detalles internos: [Arquitectura](doc/dev/02-architecture.es.md).

La participación en la comunidad sigue nuestro [Código de conducta](CODE_OF_CONDUCT.md). Informa de vulnerabilidades en privado siguiendo la [política de seguridad](SECURITY.md).

## Licencia

Apache License 2.0; consulta [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> de <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Sitio web</a> · <a href="https://octomind.run/docs/">Documentación</a>
</div>
