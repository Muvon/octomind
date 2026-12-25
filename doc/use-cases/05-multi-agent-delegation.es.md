# Delegar trabajo en roles de tap

Da al coordinador el servidor de orquestación y la herramienta `orchestration:tap` para ejecutar roles instalados en segundo plano
y leer respuestas.

Para arrancar un rol instalado, llama a `tap`:

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind empareja el prompt con el mejor agente instalado y lo arranca; la respuesta nombra el `role` y el
`title` coincidentes. Si ninguno encaja, `run` no arranca nada y devuelve un error que lista los más cercanos. Si el usuario o tus
instrucciones especifican un rol, pasa ese nombre exacto directamente en `role`. No hace falta que aparezca en las sugerencias; Tap
arranca el rol pedido o informa por qué no puede.

`run` arranca en segundo plano y devuelve su ID. Al terminar, su resultado llega a tu sesión como un mensaje nuevo etiquetado
con el ID y el rol. Usa estos argumentos para inspeccionarlo, enviarle mensajes, reanudarlo o detenerlo:

```json
{"action": "list"}
```

Mientras el agente corre, envía un seguimiento para su siguiente turno libre. Sigue trabajando en el turno actual
y recibe el mensaje encolado en la misma conversación:

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

Cuando termine, usa `run` para reanudarlo:

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

Un agente que declara la capacidad `orchestration` puede arrancar copias de sí mismo: pon `role` con su propio nombre, u omite `role` cuando no alcance ningún otro agente. Añade `"readonly": true` para arrancar una copia de solo lectura que explore o revise sin cambiar archivos. Varias copias con escritura pueden correr a la vez sobre archivos distintos. Una copia no puede arrancar más copias.

`list` lista las ejecuciones de la sesión actual, no el catálogo de roles instalados. Omitir `session` en un seguimiento arranca un
agente nuevo. Reanudar un tap aún en marcha devuelve un error de ocupado.

El emparejado necesita que el modelo local de embeddings esté listo, y `run` devuelve un error si falla. Un prompt vago puede no
coincidir con ningún agente. La acción `capability` es distinta: activa las herramientas que necesita tu prompt y nunca arranca
un agente. Si nada coincide, devuelve una lista vacía en vez de un error:

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## Crear un especialista para una sesión

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create` devuelve una etiqueta de la forma `<namespace>:<name>`. Un rol de tap base crea en su propio espacio de nombres; un rol de tu configuración local crea en el espacio `personal`. Las variantes, copias y ejecuciones de solo lectura no pueden crear roles.

Ejecuta la etiqueta devuelta con `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`.
El rol es privado de la sesión que lo creó. Sin herramientas indicadas no hay herramientas. `tools` nombra herramientas que el creador pueda llamar ahora; no se pueden conceder las de los servidores de orquestación, runtime y local, ni `code`, `search_tools`, `context`. El `model` opcional sustituye el modelo. Crear el mismo nombre de nuevo en la sesión sustituye la definición.

El tap personal es una carpeta local que posee Octomind en `<data dir>/personal-tap/`. No es un clon de Git y no se actualiza desde Git. Los roles guardados viven en ella en `agents/<namespace>/<name>.toml`.

Para conservar el rol en sesiones posteriores, guárdalo en el tap personal. No se pide aprobación:
`{"action":"persist","role":"RETURNED_TAG"}`.
Las sesiones posteriores encuentran el rol guardado: `run` puede emparejarlo y `role` nombrarlo. Guardar de nuevo sobrescribe el anterior. Se rechaza cuando otro tap aporta esa etiqueta.

Un rol guardado conserva la lista fija de herramientas con que se creó. Para cambiar su prompt o herramientas, créalo de nuevo con el mismo nombre y vuelve a guardarlo. Un nombre ya guardado en el tap personal puede crearse otra vez; se usa la copia de la sesión hasta guardarlo de nuevo.

Para borrar un rol guardado usa `{"action":"unpersist","role":"RETURNED_TAG"}`. Solo se pueden borrar roles de tu propio espacio de nombres.

El directorio de trabajo y el modo de solo lectura pertenecen a la ejecución, no a la definición.

## Ver también

- [Herramientas MCP](../usage/07-mcp-tools.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Roles](../usage/06-roles.es.md)
- [Flujos de desarrollo propios](03-custom-development-workflow.es.md)
- [Webhooks por eventos](02-event-driven-agent.es.md)
