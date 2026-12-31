# Supervisor: las comprobaciones de finalización, la planificación y las notas de bucle vienen ahora de Besydr

Octomind ya no trae supervisor: las comprobaciones de finalización y de herramientas, los planes, las notas de bucle y las lecciones vienen de Besydr. Hasta la versión 31 de la configuración, ese trabajo, junto con la condensación de salidas largas de herramientas, formaba parte de Octomind. **Besydr** es un programa aparte que Octomind ejecuta como plugin. Esta página explica cómo Octomind lista y arranca el plugin, qué sigue haciendo Octomind por sí mismo y adónde fueron a parar los ajustes antiguos.

## Qué es un plugin

Un plugin es un programa al que Octomind envía eventos (inicio de sesión, cada prompt, antes y después de las llamadas de herramientas, el fin
de un turno) y cuyas respuestas aplica. El protocolo se describe en [Plugins](../integration/05-plugins.es.md) y está
implementado en `src/plugins/`. Besydr es el único plugin que lista una configuración nueva.

## Qué hace Besydr

La documentación de Besydr describe cada parte, su interruptor y sus límites:

- [Mecánica](https://besydr.com/docs/mechanics): la comprobación de finalización, la admisión de herramientas, la condensación de salidas grandes,
  el gestor de planes, las notas de bucle y falta de progreso, las reglas permanentes y las filas extra de `/info`.
- [Aprendizaje](https://besydr.com/docs/learning): lecciones entre sesiones y el comando `/learning`. Ver también
  [Aprendizaje entre sesiones](13-learning.es.md).
- [Configuración](https://besydr.com/docs/configuration): todos los ajustes de Besydr, incluidos sus modelos.

Besydr es gratis con Octomind y allí no necesita licencia.

## Cómo Octomind lista y arranca el plugin

Una configuración nueva tiene una entrada en la clave raíz `plugins`. Es una tabla en línea, así que la clave queda por encima de la primera
cabecera `[table]` de `config.toml`:

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` significa que Octomind arranca `besydr connect` y habla con él por entrada y salida estándar. Ese comando
  se une al servidor Besydr compartido por todos tus clientes y lo arranca cuando no está en marcha.
- Cuando el programa `besydr` no está instalado, Octomind lo descarga en el primer uso desde la versión firmada que nombra
  `install_manifest`. La versión debe estar firmada con `install_key` o no se instala nada. Octomind nunca
  actualiza el programa por su cuenta.
- Claves de proveedor: Besydr lee la clave del hub de Octomind que guarda `octomind login`, así que un usuario con sesión iniciada no configura nada.
  Sin esa sesión, sus dos modelos necesitan otro proveedor y otra clave: ejecuta `octomind configure`, elige tu proveedor y responde `y` a la pregunta sobre Besydr. Hasta entonces Besydr está apagado. No envía peticiones a ningún modelo, y cada sesión dice al empezar qué falta.

Las configuraciones escritas antes de la versión 32 reciben esta entrada cuando Octomind las actualiza, salvo que ya listen un plugin
llamado `besydr`.

## Cómo desactivarlo

Añade `enabled = false` a la entrada `besydr` o quítala. Octomind funciona entonces como un bucle de agente simple. Ya no existe el
interruptor `supervisor.enabled`. Un plugin que no está listado, o está con `enabled = false`, no recibe nada.

Para desactivar partes concretas de Besydr (por ejemplo la condensación o el aprendizaje), cambia el archivo de configuración de Besydr, no el de
Octomind.

## Qué hace Octomind sin él

Con o sin plugin, Octomind sigue ejecutando:

- el bucle del agente, las herramientas y servidores MCP, las sesiones y la contabilidad de costos;
- la compresión de conversaciones largas, incluido `/done`;
- las reglas de `.agents/guardrails.toml` (ver [Salvaguardas](18-guardrails.es.md));
- el almacenamiento y la visualización del plan (`/plan`). El agente no tiene herramienta para cambiarlo; un plugin lo crea y lo avanza;
- la línea de estado: el agente termina cada respuesta con una línea oculta que informa su estado, que Octomind lee y
  quita antes de mostrarla;
- una parada estricta de bucles de herramientas desbocados: cuando `max_identical_rounds` rondas seguidas (por defecto `10`) repiten llamadas y
  resultados ya vistos desde el último resultado nuevo, el turno termina con un aviso que nombra la llamada repetida. `0` desactiva
  la parada. Es una clave raíz de `config.toml`, y `-c max_identical_rounds=0` la define para una ejecución;
- sus propias reglas sobre qué habilidad y capacidad activa una petición, qué agente recibe una tarea delegada y
  qué resultados de herramientas resume una compresión.

Octomind puede pedir a los plugins juicios sobre la activación de habilidades y capacidades y sobre la compresión. Sin respuesta
se mantiene el resultado de la regla. El emparejado automático de agentes no pide juicio a ningún plugin. Ver
[Plugins: judge](../integration/05-plugins.es.md#judge).

Sin el plugin no hay comprobación de finalización, ni admisión de herramientas, ni aprendizaje entre sesiones, ni condensación de
salidas de herramientas, ni gestor de planes.

## Cuando el plugin no funciona

Cuando el plugin no responde a un evento, Octomind sigue sin esa respuesta y pone en cola un aviso. Un plugin ocupado
no se da por muerto: mientras trabaja en una respuesta se lo dice a Octomind, y este sigue esperando, como máximo
una hora. Tras tres eventos seguidos sin respuesta, el plugin se pausa 30 segundos y se vuelve a probar con el siguiente
evento. Cada intento fallido duplica la pausa, hasta 10 minutos; un evento respondido la termina, con el aviso
`plugin 'besydr' answers again`. Una conexión cerrada se vuelve a abrir antes del siguiente evento. Un plugin que no
puede arrancarse queda desactivado en esa sesión, y la siguiente lo intenta de nuevo.

Octomind imprime ese aviso en la salida de error estándar y solo cuando es una terminal y el formato de salida no es
`jsonl`. Un plugin pausado o que no pudo arrancarse se informa también donde no se muestran avisos:
`octomind run` imprime el aviso como error en la salida de error estándar, también con `--format jsonl` o con ella enviada
a un archivo, y los servidores ACP y WebSocket escriben la misma línea en su archivo de registro. La sesión continúa sin el
plugin hasta que vuelva a responder.

## Adónde fueron a parar los ajustes antiguos

La versión 32 de la configuración quitó de `config.toml` las tablas `[supervisor]` (con todas sus subtablas) y `[decision]`.
Sus ajustes están ahora en el archivo de configuración de Besydr, descrito en
[la página de configuración de Besydr](https://besydr.com/docs/configuration).

Cuando Octomind actualiza una configuración, guarda sin cambios las tablas quitadas en
`besydr-carry/supervisor.toml`, en la carpeta donde está `config.toml`. Besydr lee ese archivo una vez, en su primera ejecución,
y pasa los ajustes correspondientes a su propio archivo. En la misma actualización se mueven otros dos valores:

- `supervisor.max_identical_rounds` pasa a ser la clave raíz `max_identical_rounds`.
- `supervisor.enabled = false` pasa a ser `enabled = false` en la entrada del plugin `besydr`.

Las anulaciones por línea de comandos como `-c supervisor.gate.enabled=false` ya no nombran un ajuste de Octomind. El
modelo `[decision]` también desapareció, y con él el comando `octomind evaluate`: Octomind no tiene modelo de evaluación propio y
Besydr responde los juicios.

Las lecciones que Octomind aprendió antes las importa Besydr en su primera ejecución.

## Ver también

- [Aprendizaje entre sesiones](13-learning.es.md)
- [Salvaguardas](18-guardrails.es.md)
- [Eficiencia de tokens](16-token-efficiency.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
