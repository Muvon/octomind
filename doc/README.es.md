# Documentación de Octomind: CLI de agente de programación con IA de código abierto

Octomind es un agente de programación con IA y un runtime de agentes de código abierto para la terminal: un solo binario en Rust, cualquier modelo y compatibilidad
nativa con herramientas MCP. Usa estas guías para instalar, configurar y operar el runtime de agentes por CLI de Octomind, o para contribuir a su
código en Rust. Empieza con una sesión de terminal y sigue las guías de automatización, integraciones y desarrollo.

## Empieza aquí

Instala el binario e inicia sesión en una cuenta de Octomind para usar el modelo predeterminado de OctoHub que viene incluido:

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` te pide confirmar un código en el navegador y en la CLI, y guarda la clave del hub en el `config/.env` del
usuario y las credenciales de la cuenta en `config/auth.json`. No cambia tu selección de modelo. Las configuraciones nuevas usan
`assistant` como agente predeterminado y `octohub:auto` como nombre de modelo. Consulta
[Instalación](usage/01-installation.es.md) e [Inicio rápido](usage/02-quickstart.es.md) para la puesta en marcha completa.

## Configurar

Revisa y valida tu configuración antes de añadir roles o herramientas:

```bash
octomind config --show
octomind config --validate
```

La configuración predeterminada está en `~/.local/share/octomind/config/` en Linux/macOS y en `%LOCALAPPDATA%/octomind/config/` en
Windows. `OCTOMIND_DATA_DIR` cambia la ubicación del estado de Octomind; por ejemplo:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

Usa [Configuración](usage/03-configuration.es.md) para la fusión y anulación de archivos, o [Proveedores de
IA](usage/04-providers.es.md#bring-your-own-keys) para aportar tus propias credenciales de proveedor.

## Operar

Crea o reanuda una sesión interactiva con nombre:

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

Dentro de una sesión, descubre comandos y revisa las herramientas activas:

```text
/help
/mcp
/exit
```

Para automatizar, pasa el prompt por stdin y elige salida `plain` o `jsonl`:

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`run` toma como argumento posicional un rol o etiqueta, no un mensaje. Consulta [Daemon y
hooks](integration/03-daemon-and-hooks.es.md) para trabajadores persistentes y [Flujos de trabajo](usage/09-workflows.es.md) para ejecuciones
de varios pasos.

## Guía de uso

| Documento | Descripción |
|----------|-------------|
| [Instalación](usage/01-installation.es.md) | Configuración recomendada, instalaciones alternativas y autocompletado |
| [Inicio rápido](usage/02-quickstart.es.md) | Primera sesión, comandos habituales y uso no interactivo |
| [Configuración](usage/03-configuration.es.md) | Ubicaciones, fusión, modelos, roles y servidores MCP |
| [Proveedores](usage/04-providers.es.md) | OctoHub, credenciales, selección de modelo y backends de CLI locales |
| [Sesiones](usage/05-sessions.es.md) | Sesiones interactivas, persistencia y entrada multimodal |
| [Roles](usage/06-roles.es.md) | Roles, prompts, permisos y acceso a herramientas |
| [Herramientas MCP](usage/07-mcp-tools.es.md) | Herramientas integradas y gestión de herramientas en ejecución |
| [Compresión](usage/08-compression.es.md) | Compresión automática del contexto |
| [Flujos de trabajo](usage/09-workflows.es.md) | Flujos de procesamiento de IA de varios pasos |
| [Comandos y agentes](usage/10-commands-and-layers.es.md) | Comandos, agentes y prompts propios |
| [Salida estructurada](usage/11-structured-output.es.md) | Salida con JSON Schema para automatizar |
| [Integración con editores](usage/12-editor-integration.es.md) | Configuración de Neovim, Zed y JetBrains |
| [Aprendizaje](usage/13-learning.es.md) | Lecciones de sesiones pasadas, del plugin Besydr |
| [Plugin Besydr](usage/14-supervisor.es.md) | Comprobaciones de finalización, planificación y condensación, del plugin Besydr |
| [Habilidades](usage/15-skills.es.md) | Habilidades y validadores que se activan solos |
| [Eficiencia de tokens](usage/16-token-efficiency.es.md) | Eficiencia de contexto y capacidades |
| [Herramientas locales](usage/17-local-tools.es.md) | Scripts del proyecto expuestos como herramientas MCP |
| [Salvaguardas](usage/18-guardrails.es.md) | Políticas y hooks deterministas del proyecto |

## Guía de integración

| Documento | Descripción |
|----------|-------------|
| [Servidor WebSocket](integration/01-websocket-server.es.md) | Sesiones remotas por WebSocket |
| [Protocolo ACP](integration/02-acp-protocol.es.md) | Integración con Agent Client Protocol |
| [Daemon y hooks](integration/03-daemon-and-hooks.es.md) | Sesiones de larga duración y escuchas de webhooks |
| [Sistema de taps](integration/04-tap-system.es.md) | Registros de agentes, habilidades, capacidades y flujos |
| [Plugins](integration/05-plugins.es.md) | Referencia para escribir un plugin: eventos, efectos y configuración |

## Casos de uso

| Documento | Descripción |
|----------|-------------|
| [Revisión de código en CI/CD](use-cases/01-ci-cd-code-review.es.md) | Revisión automática con salida estructurada |
| [Agente guiado por eventos](use-cases/02-event-driven-agent.es.md) | Sesiones daemon activadas por webhooks |
| [Flujo de trabajo propio](use-cases/03-custom-development-workflow.es.md) | Flujos de desarrollo de varias etapas |
| [Panel web](use-cases/04-web-dashboard-integration.es.md) | Sesiones embebidas mediante WebSocket |
| [Delegación entre agentes](use-cases/05-multi-agent-delegation.es.md) | Delegar trabajo en agentes especializados |
| [Servidores MCP dinámicos](use-cases/06-dynamic-mcp-servers.es.md) | Configurar servidores de herramientas en ejecución |
| [Tareas programadas](use-cases/07-scheduled-tasks.es.md) | Mensajes temporizados y trabajo recurrente |
| [Desarrollo de larga duración](use-cases/08-long-running-development.es.md) | Sesiones con nombre y reanudación |
| [Hooks propios](use-cases/09-custom-hooks.es.md) | Integración de webhooks con scripts |
| [Agente seguro: sandbox y salvaguardas](use-cases/10-safe-agent-sandbox-and-guardrails.es.md) | Bloquea comandos destructivos y verifica el trabajo del agente |
| [Gasto de IA predecible](use-cases/11-keep-ai-spend-predictable.es.md) | Puntos de control de gasto, modelos por rol e informes de uso |
| [Que «hecho» signifique hecho](use-cases/12-make-done-mean-done.es.md) | Comprobación de finalización, del plan y un validador de pruebas |
| [Convenciones del proyecto con habilidades](use-cases/13-teach-project-conventions-with-skills.es.md) | Habilidades autoactivables y validadores de convenciones |
| [Aprender de sesiones pasadas](use-cases/14-learn-from-past-sessions.es.md) | Lleva las correcciones a la siguiente sesión |
| [Scripts del proyecto como herramientas](use-cases/15-expose-project-scripts-as-tools.es.md) | Que el agente ejecute tus comprobaciones como herramientas locales |
| [Crear y compartir un agente](use-cases/16-build-and-share-an-agent.es.md) | Crea, publica e instala un agente de tap |
| [Entender una base de código](use-cases/17-understand-an-unfamiliar-codebase.es.md) | Familiarizarse con un repositorio desconocido citando el código |
| [Código privado, modelos locales](use-cases/18-private-code-with-local-models.es.md) | Envía roles privados a Ollama y el resto a la nube |
| [Segunda opinión en paralelo](use-cases/19-compare-models-with-parallel-fanout.es.md) | Ramas paralelas y un paso de juez |
| [Investigación con reparto dinámico](use-cases/20-research-a-topic-with-dynamic-fanout.es.md) | Investigaciones paralelas dirigidas por un planificador |
| [Bucle implementar, revisar, corregir](use-cases/21-implement-review-fix-loop.es.md) | Flujo en grafo acotado hasta que pase la revisión |
| [Notas de versión desde Git](use-cases/22-release-notes-from-git-history.es.md) | Borradores sencillos y datos de versión validados por esquema |

## Guía de desarrollo

| Documento | Descripción |
|----------|-------------|
| [Compilar desde el código](dev/01-building-from-source.es.md) | Configuración de Rust y compilaciones de desarrollo |
| [Arquitectura](dev/02-architecture.es.md) | Módulos del código y flujos internos |
| [Desarrollo de servidores MCP](dev/03-mcp-server-development.es.md) | Crear servidores MCP para Octomind |
| [Benchmark de aprendizaje](dev/05-learning-benchmark.es.md) | Benchmark del contrato de recuperación y consolidación |

## Preguntas frecuentes

Si el shell no encuentra el binario tras la instalación predeterminada, añade el directorio del instalador al path del
shell actual:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Si el inicio de sesión no puede abrir un navegador local, imprime la URL:

```bash
octomind login --no-browser
```

Si un comando con tubería se queda colgado, asegúrate de que el productor cierre stdin; Octomind lee el prompt completo antes de empezar. Para
errores de configuración y credenciales, empieza con `octomind config --validate` (arriba) y las guías de abajo.

## Solución de problemas y referencia

| Documento | Descripción |
|----------|-------------|
| [Problemas habituales](troubleshooting/01-common-issues.es.md) | Instalación, configuración, proveedores y sesiones |
| [Guía de migración](troubleshooting/02-migration-guide.es.md) | Actualizar configuraciones antiguas |
| [Referencia de la CLI](reference/01-cli-reference.es.md) | Subcomandos y opciones de la CLI |
| [Comandos de sesión](reference/02-session-commands.es.md) | Comandos de barra interactivos |
| [Referencia de configuración](reference/03-config-reference.es.md) | Campos de configuración y valores predeterminados |
| [Variables de entorno](reference/04-environment-variables.es.md) | Credenciales, anulaciones y variables de ejecución |

## Ver también

- [Arquitectura](dev/02-architecture.es.md)
- [Referencia de la CLI](reference/01-cli-reference.es.md)
- [Problemas habituales](troubleshooting/01-common-issues.es.md)
- [Repositorio en GitHub](https://github.com/muvon/octomind)
- [Incidencias](https://github.com/muvon/octomind/issues)
- [Debates](https://github.com/muvon/octomind/discussions)
- [Biblioteca de proveedores](https://github.com/muvon/octolib)
- [Pasarela OctoHub](https://github.com/Muvon/octohub)
