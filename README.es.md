<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind — arnés de código abierto para agentes de programación" />
  </a>

  <h3>Un agente de programación de código abierto para tu terminal. Úsalo con el modelo que elijas.</h3>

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

Octomind lee y edita tu código, ejecuta comandos y busca en tu repositorio. Funciona con OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama y otros proveedores. No te pide aprobar cada llamada a una herramienta: escribes en un archivo [reglas](#guardrails-políticas-como-código) sobre lo que no debe hacer, así que el mismo agente puede ejecutarse en CI sin nadie mirando. Por defecto ese archivo no existe, y puede usar todas las herramientas que su rol permite.

Instálalo en macOS (Apple Silicon) o Linux y arráncalo en tu proyecto. La primera ejecución pregunta qué proveedor de modelos usar. [Windows, Homebrew y otras opciones](#instalación).

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

Con el mismo modelo que Codex CLI, Octomind usó cerca de un tercio menos de tokens por tarea resuelta con gpt-6.1-sol y la mitad con gpt-6.2-astra. Frente a [Freehand](https://github.com/microsoft/FreeHand), el agente de una sola herramienta de Microsoft, con gpt-6.3-astra, resolvió el mismo número de tareas sueltas con aproximadamente los mismos tokens por resolución:

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind frente a Codex CLI, Freehand y Pi con el mismo modelo, suite GOLD de octobench, 5 rondas por cliente. gpt-6.1-sol: tareas sueltas resueltas 38 de 65 en ambos, tokens por resolución 3.4M en Codex CLI y 2.2M en Octomind, costo por resolución $0.59 y $0.45. gpt-6.2-astra: resueltas 56 de 65 en Codex CLI y 53 de 65 en Octomind, tokens por resolución 3.0M y 1.5M, costo por resolución $1.85 y $1.15. gpt-6.3-astra: resueltas 54 de 65 en Freehand y en Octomind, tokens por resolución 1.7M en ambos, costo por resolución $1.45 en Freehand y $1.37 en Octomind. Par aparte con gpt-6.3-astra: resueltas 56 de 65 en Pi y 53 de 65 en Codex CLI, tokens por resolución 3.1M y 2.9M, costo por resolución $1.88 y $1.81">
    </picture>
  </a>
</p>

Las tasas de resolución en tareas sueltas fueron iguales con gpt-6.1-sol y, frente a Freehand, con gpt-6.3-astra, y no mostraron una diferencia clara con gpt-6.2-astra (56 de 65 para Codex CLI, 53 de 65 para Octomind). Pi y Codex CLI se ejecutaron con gpt-6.3-astra como un par aparte y resolvieron 56 y 53 de 65. [Cifras y registros por ronda](#octomind-frente-a-codex-cli-freehand-y-pi-con-el-mismo-modelo).

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind arregla el error de rangos anidados, pasa las siete pruebas y deja el archivo de pruebas sin cambios">
  </a>
</p>

La [demo grabada de corrección de un error](examples/fix-a-bug): dos pruebas que fallan, un arreglo del agente y una nueva ejecución independiente de las pruebas.

Octomind es de código abierto bajo Apache 2.0. La instalación por defecto también descarga [Besydr](#besydr), un plugin gratuito y de código cerrado que planifica el trabajo, lo revisa y aprende de él. Una línea de configuración lo desactiva.

## Cómo funciona

El diagrama sigue un turno, desde tu mensaje hasta la respuesta: qué llega a ver el modelo, cómo ejecuta herramientas, cuándo puede terminar el turno y qué recuerda la siguiente sesión. Octomind, a la izquierda, ejecuta el bucle. [Besydr](https://besydr.com), a la derecha, es consultado en cinco puntos de él.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Dos carriles. Octomind (código abierto) ejecuta el bucle del agente: prompt, ensamblado del contexto (AGENTS.md y habilidades, compresión), modelo, bucle de herramientas (guardas, herramientas MCP, hooks, parada por repetición), fin del turno, validadores, respuesta. Besydr (código cerrado, gratis con Octomind, besydr.com) responde a cinco eventos de ese bucle: en cada prompt añade las lecciones que coinciden y las reglas permanentes, antes de las herramientas puede rechazar una llamada, después de las herramientas condensa resultados grandes y añade notas sobre el bucle, cuando el modelo dice que ha terminado ejecuta la comprobación de finalización, y con /done o al salir aprende lecciones que las sesiones posteriores recuerdan">
</picture>

- **Lo que ve el modelo** se construye una vez por cada mensaje del usuario, no en cada ronda de herramientas: `AGENTS.md`, las habilidades cuyas reglas coinciden con el prompt (carpetas `SKILL.md` estándar) y los paquetes de herramientas que esas habilidades necesitan (arrancan sus propios servidores MCP bajo demanda). Besydr añade las pocas lecciones pasadas que coinciden y tus reglas permanentes. [Habilidades](doc/usage/15-skills.es.md) · [Aprendizaje](doc/usage/13-learning.es.md)
- **La compresión** sustituye los turnos antiguos por un resumen cuando la conversación se alarga. Los mensajes originales se quedan en el archivo de la sesión, y el resumen dice de qué bloque del archivo salió cada parte. El agente puede recuperar cualquier bloque palabra por palabra con la herramienta `recall`. Llega como un resultado de herramienta normal, así que los mensajes anteriores no cambian y la caché de prompts sigue siendo válida. [Compresión](doc/usage/08-compression.es.md)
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

Besydr también crea y avanza el plan que muestra `/plan`. Una configuración nueva incluye Besydr, y Octomind lo descarga en el primer uso; un solo servidor Besydr atiende después todas tus sesiones. Pon `enabled = false` en su entrada para ejecutar un bucle de agente simple sin él. [Cómo ejecuta Octomind Besydr](doc/usage/14-supervisor.es.md) · [Protocolo de plugins](doc/integration/05-plugins.es.md) · [Aprendizaje](doc/usage/13-learning.es.md) · [Documentación de Besydr](https://besydr.com/docs)

## Por qué Octomind

Octomind está hecho para tareas largas y para ejecuciones que nadie está mirando:

- **Reglas en un archivo en lugar de ventanas de aprobación.** Los [guardrails](doc/usage/18-guardrails.es.md) son reglas TOML y scripts: las guardas se ejecutan antes de una llamada a herramienta, los hooks después de su resultado y los validadores después de un turno. Nadie tiene que hacer clic en nada, así que también funcionan en CI, en daemons y en ejecuciones programadas.
- **Benchmarks publicados.** Las tareas, los registros por ronda y una guía de reproducción están enlazados desde los [benchmarks](#benchmarks).
- **Agentes listos para usar.** `octomind run developer` descarga un agente empaquetado (prompt, modelo, servidores MCP, permisos de herramientas) desde un [tap](doc/integration/04-tap-system.es.md). Un agente es un archivo, `agents/<name>/default.toml`, y sus especialidades son habilidades que se cargan cuando tu petición coincide con ellas; un tap privado puede añadir variantes como `acme:reviewer`. Publica los tuyos con un solo repositorio.
- **Sesiones largas.** La [compresión](doc/usage/08-compression.es.md) acorta la parte antigua de una conversación larga y conserva la tarea y tus últimos mensajes.
- **Aprende el proyecto mientras trabajas.** A través de [Besydr](https://besydr.com), las correcciones y reglas que expresas se convierten en lecciones, citadas con tus propias palabras y limitadas al proyecto y al rol, y vuelven en sesiones posteriores. [Aprendizaje](doc/usage/13-learning.es.md)
- **Cualquier modelo, cualquier presupuesto.** Usa el hub de Octomind o tu propia clave (OpenRouter, Anthropic, OpenAI, DeepSeek, Ollama y más), elige un modelo por rol y limita el gasto por petición y por sesión. Al llegar al límite de sesión, una sesión de terminal pregunta y/N; al llegar al límite de petición, detiene la petición. Una ejecución no interactiva se detiene con el código de salida 75 en cualquiera de los dos límites.
- **Configuración en TOML simple.** Defines modelos, herramientas, roles, guardrails y presupuestos en archivos TOML, sin escribir código.

```bash
# Interactivo
octomind run developer

# No interactivo: CI, scripts, automatización
echo "Explain the auth module" | octomind run developer --format plain

# Daemon: mantenlo vivo y háblale desde otra terminal
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## Inicio rápido

**1. Instala** (macOS, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

En Windows, en PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```
En macOS, también puedes instalarlo con Homebrew:

```bash
brew install muvon/tap/octomind
```

**2. Elige de dónde vienen los modelos.** Arranca octomind una vez en una terminal:

```bash
octomind
```

Antes de escribir una configuración, la primera ejecución interactiva pregunta de dónde obtener los modelos:

- **Octomind hub** (recomendado): un solo inicio de sesión en el navegador, `auto` elige un modelo para cada trabajo y se paga con créditos que compras.
- **Tu propio proveedor**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud y todos los demás proveedores que admite octomind. Octomind pide la clave con entrada oculta, la guarda en su propio `.env` (que solo tú puedes leer) y lista los modelos del proveedor para que elijas. Un mismo modelo puede servir al agente principal y a la compresión, o puedes elegir cada uno.
- **En este equipo**: elige `local` para cualquier servidor de modelos que ejecutes. No necesita clave y lista los modelos que tiene ese servidor. La dirección por defecto es `localhost:11434`, la que usa Ollama; define `LOCAL_API_URL` para otro servidor. Besydr tiene sus propios ajustes de modelos.
- **Omitir**: conserva los valores incluidos (`octohub:auto`).

Ejecuta `octomind configure` para cambiarlo más adelante. Los scripts, la entrada por tubería y las ejecuciones con `--format` nunca ven esta pantalla; usan la configuración por defecto.

**3. Ejecuta un agente** en tu proyecto:

```bash
cd ~/your/project
octomind run developer
```

Ya estás en una sesión con el agente `developer`. Lee tu código y ejecuta comandos por sí mismo. La interfaz es un prompt de línea simple con renderizado de markdown: no hay TUI que aprender, así que funciona por SSH, en `tmux` y en los logs de CI. La primera vez que ejecutas un agente, puede instalar sus herramientas y pedir credenciales.

> `developer` viene del tap por defecto [`muvon/tap`](https://github.com/muvon/octomind-tap), no de tu configuración local. `octomind run` a secas inicia el `default` de la configuración, `assistant`, el asistente global. Un rol de tu configuración con el mismo nombre que un agente del tap tiene prioridad sobre ese agente.

## Benchmarks

Medidos en [octobench](https://github.com/Muvon/octobench), un benchmark construido con pull requests fusionadas en proyectos de código abierto. Cada agente trabaja en el repositorio anterior al arreglo; las pruebas reservadas del arreglo fusionado deciden si pasa o falla. Son resultados publicados, no una medición de este checkout.

### Octomind frente a Codex CLI, Freehand y Pi con el mismo modelo

La suite GOLD de octobench consta de 13 tareas sueltas y dos secuencias de 15 turnos que desbordan la ventana de contexto del modelo. Para cada modelo, Octomind y otro cliente ejecutaron la suite cinco veces con el mismo esfuerzo de razonamiento y la misma ventana de contexto, entre el 8 de noviembre y el 23 de diciembre de 2026. Después, Pi y Codex CLI ejecutaron la suite con gpt-6.3-astra como segundo par, también cinco veces, entre el 23 y el 27 de diciembre. Una resolución es una tarea suelta superada o un turno de secuencia superado.

| Modelo | Cliente | Tareas sueltas resueltas | Turnos de secuencia superados | Tokens por resolución | Costo por resolución |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1.7M | $1.45 |
| | Octomind | 54/65 | 137/140 | 1.7M | $1.37 |
| gpt-6.3-astra, segundo par | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |

- **Las mismas resoluciones, menos tokens que Codex CLI.** Con gpt-6.1-sol ambos clientes resolvieron 38 de 65 tareas sueltas y los 140 turnos de secuencia puntuados. Una ronda usó 76.6M tokens con Octomind y 122.4M con Codex CLI.
- **La diferencia de resoluciones con gpt-6.2-astra no es clara.** Codex CLI resolvió 56 tareas sueltas y Octomind 53; la prueba pareada de octobench da p=0.45. Una ronda usó 54.5M tokens con Octomind y 114.8M con Codex CLI.
- **Cerca de Freehand con gpt-6.3-astra.** Ambos resolvieron 54 de 65 tareas sueltas. Una ronda costó $52.47 con Octomind y $56.05 con Freehand: los tokens totales fueron parecidos, pero Freehand pagó el precio de entrada completo por más de ellos y escribió más salida ([por qué difiere el costo](https://octomind.run/blog/octomind-vs-freehand)). Octomind falló tres turnos de secuencia y Freehand ninguno; los tres fallos fueron en comprobaciones que el prompt original no mencionaba ([enmienda del protocolo](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)).
- **Octomind usó menos tokens en la secuencia más larga, Freehand en la mayoría de los demás elementos.** La secuencia de DuckDB consumió una mediana de 16.3M tokens con Octomind y 29.9M con Freehand. Freehand usó menos tokens en la secuencia de ESLint (2.4M frente a 5.6M) y en 12 de las 13 tareas sueltas. Elemento por elemento, en el trabajo que ambos resolvieron, Freehand también fue más barato (índice de costo relativo 0.82 frente a 1.09), y sus rondas usaron menos tiempo de agente (2.8 horas frente a 3.6).
- **Pi y Codex CLI se ejecutaron con gpt-6.3-astra como un par aparte.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) resolvió 56 de 65 tareas sueltas y Codex CLI 53, una diferencia que no es clara; ambos superaron los 140 turnos de secuencia puntuados. Una ronda usó 120.9M tokens con Pi y 110.8M con Codex CLI, casi todos lecturas de caché, y tomó 4.3 y 3.1 horas de tiempo de agente. Una ronda del primer par usó 63.2M tokens con Octomind y 64.8M con Freehand. Los pares se ejecutaron en fechas distintas y un prompt de ESLint tenía otra redacción ([enmienda del protocolo](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)), así que las cifras de pares distintos muestran la escala y no son una comparación controlada.
- **Todas las rondas están publicadas.** Hojas de resultados: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra). Registros por ronda: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md). Cómo se eligió la suite: [GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md).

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

## Guardrails: políticas como código

Pon un `.agents/guardrails.toml` en tu repositorio y Octomind aplica sus reglas a cada sesión que inicies ahí. No hay código que compilar ni plugin que instalar.

```toml
# Denegación previa: bloquea un tipo de llamadas antes de que se ejecuten
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Regla condicional: solo se activa después de que el agente haya ejecutado git status en esta sesión
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| Capa | Cuándo se ejecuta | Qué hace |
|---|---|---|
| **Guardas** | Antes de una llamada a herramienta | Bloquean una llamada según su capacidad (el tipo de herramienta, como `shell`), sus argumentos (regex) y lo que ya se ejecutó en la sesión. El agente recibe tu mensaje en lugar de un resultado. |
| **Hooks** | Después del resultado de una herramienta | Ejecutan tu script. Si sale con un código distinto de cero, el agente recibe su stdout como mensaje y puede corregir un error de lint o de formato en el mismo turno. |
| **Validadores** | Después de un turno | Ejecutan tu script cuando el agente termina. Si sale con un código distinto de cero, el agente recibe su stdout y empieza otro turno, así que nadie tiene que aprobar el cambio a mano. |

Si conoces los hooks de Claude Code: las guardas son denegaciones `PreToolUse` declaradas en TOML, los hooks son `PostToolUse`, los validadores son `Stop`; no hacen falta scripts para los casos comunes.

Ejemplos de scripts de hooks y validadores: [guía de guardrails](doc/usage/18-guardrails.es.md).

## Un arnés, cinco interfaces

Tus roles, herramientas y guardrails funcionan igual en las cinco.

| Interfaz | Úsala para | Documentación |
|---|---|---|
| CLI interactiva | Trabajo diario, cualquier ámbito | [Sesiones](doc/usage/05-sessions.es.md) |
| No interactiva (`--format plain` / `jsonl`) | CI, scripts, tareas programadas | [Referencia de la CLI](doc/reference/01-cli-reference.es.md) |
| Daemon + `send` | Agentes en segundo plano, monitorización continua | [Daemon y hooks](doc/integration/03-daemon-and-hooks.es.md) |
| WebSocket (`octomind server`) | Plugins de IDE, paneles, integraciones | [Servidor WebSocket](doc/integration/01-websocket-server.es.md) |
| ACP (`octomind acp`) | El agente dentro de Zed, JetBrains, VS Code, Neovim o cualquier editor con ACP | [Protocolo ACP](doc/integration/02-acp-protocol.es.md) |

¿Necesitas resultados legibles por máquina? Pasa `--schema schema.json` para restringir la respuesta final a un JSON Schema (requiere un modelo con soporte de salida estructurada). Consulta [Salida estructurada](doc/usage/11-structured-output.es.md).

## Funciones

| Función | Qué obtienes | Más información |
|---|---|---|
| **Agentes y taps** | Agentes empaquetados con modelo, prompt, servidores MCP y permisos; instalan las dependencias de sus herramientas en el primer uso | [Sistema de taps](doc/integration/04-tap-system.es.md) |
| **Roles** | Modelo, prompt de sistema y herramientas por rol | [Roles](doc/usage/06-roles.es.md) |
| **Workflows** | Flujos de varios pasos, cada uno con su modelo y conjunto de herramientas | [Workflows](doc/usage/09-workflows.es.md) |
| **Cliente MCP** | Servidores stdio y Streamable HTTP, con OAuth; activa o desactiva servidores a mitad de sesión | [Herramientas MCP](doc/usage/07-mcp-tools.es.md) |
| **Agent Skills** | Habilidades `SKILL.md` estándar del espacio de nombres del tap de la sesión, del `.agents/skills/` del proyecto y de `~/.agents/skills/`, en ese orden. Se activan bajo demanda, así que tu contexto se mantiene pequeño | [Habilidades](doc/usage/15-skills.es.md) |
| **Herramientas locales del proyecto** | Los scripts ejecutables en `.agents/tools/` se registran automáticamente como herramientas | [Herramientas locales](doc/usage/17-local-tools.es.md) |
| **Plugins y `AGENTS.md`** | Plugins de agente (`plugin.json` + habilidades + `mcp.json`) desde taps, `.agents/plugins/` o `~/.config/agents/plugins/`; el `AGENTS.md` del proyecto se carga al iniciar la sesión | [Configuración](doc/usage/03-configuration.es.md) |
| **Besydr** | Planifica el trabajo, comprueba que está terminado, acorta las salidas largas de herramientas y guarda lecciones por proyecto y rol. Es un programa aparte de código cerrado, por ahora gratis con Octomind, que Octomind ejecuta como plugin; `enabled = false` lo desactiva | [besydr.com](https://besydr.com), [Cómo lo ejecuta Octomind](doc/usage/14-supervisor.es.md), [Aprendizaje](doc/usage/13-learning.es.md) |
| **Sandbox** | `--sandbox` bloquea las escrituras fuera del directorio de trabajo, salvo en unas pocas rutas como `~/.local/share` y las carpetas temporales. Usa Landlock (Linux) o Seatbelt (macOS), y lo heredan cada shell, servidor MCP y subagente | [Referencia de configuración](doc/reference/03-config-reference.es.md) |
| **Eficiencia de tokens** | Costos calculados con los precios de la caché de prompts, y compresión que se ejecuta cuando debería ahorrar más de lo que cuesta | [Eficiencia de tokens](doc/usage/16-token-efficiency.es.md) |

### Agentes

```bash
octomind run developer            # trabajo de ingeniería
octomind run doctor               # preguntas de salud
octomind run lawyer               # preguntas legales; los procedimientos de cada jurisdicción son habilidades
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # precarga una habilidad especializada
octomind run developer --readonly # solo pueden ejecutarse las herramientas marcadas como de solo lectura
```

Al ejecutar un agente se obtiene su manifiesto del registro de taps, se instalan los binarios necesarios, se resuelven las credenciales, se arrancan los servidores MCP adecuados y después se abre la sesión.

Crea y registra el tuyo:

```bash
octomind tap init yourteam/my-tap   # genera la estructura, valida, hace git init y registra en local
octomind tap yourteam/my-tap        # en otra máquina, después de publicarlo en GitHub
```

El prefijo `octomind-` se añade automáticamente: `yourteam/my-tap` corresponde al repositorio
`yourteam/octomind-my-tap`.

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

Ejecuta `octomind configure` en cualquier momento para cambiar entre el hub y tu propio proveedor. Solo cambia los dos nombres de modelo (principal y compresión) y conserva el resto de tu configuración y sus comentarios.

**Octomind hub**: elige el hub en `octomind configure`, o ejecuta `octomind login` (confirmas un código en el navegador, como con `gh auth login`). De las dos formas, la clave del hub se guarda en tu máquina. La configuración por defecto ya usa `octohub:auto`. [Más información](https://octomind.run/hub).

**Usa tu propia clave**: elige tu proveedor en `octomind configure`. Para configurarlo a mano, define la variable de entorno del proveedor (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) y apunta las tablas de modelos hacia él. El perfil de compresión también usa `octohub:auto` por defecto, así que actualiza ambos:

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

Octomind envía datos de uso anónimos: qué comandos, herramientas y modelos se usan, además de tiempos, recuentos de tokens, tipos de error y el archivo y la línea de código de Octomind donde se produjo un panic. Nunca envía tu código, prompts, rutas de archivos, argumentos de herramientas ni valores de entorno. La primera ejecución en una terminal avisa una vez de que la telemetría está activada, y `OCTOMIND_TELEMETRY=log` imprime el contenido en lugar de enviarlo. Puedes desactivarla de tres formas:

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
- [Incidencias abiertas](https://github.com/muvon/octomind/issues)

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
