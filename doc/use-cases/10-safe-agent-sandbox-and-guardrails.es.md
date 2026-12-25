# Bloquear comandos destructivos y comprobar el trabajo del agente

Prepara límites de sandbox, salvaguardas de comandos y verificación para que un agente autónomo no pueda dañar archivos ni saltarse comprobaciones.

## El problema

Dejas que un agente trabaje en un repositorio y luego descubres que borró un directorio, escribió en tu carpeta personal o
terminó sin comprobar el resultado. Con instrucciones solas te toca revisar cada llamada de herramienta. Necesitas un límite
del sistema de archivos, denegaciones explícitas para comandos conocidos y una prueba que puedas inspeccionar tras el turno.

## Qué vas a preparar

- El [límite de sistema de archivos `--sandbox`](../reference/01-cli-reference.es.md) para Octomind y sus procesos hijos.
- [Salvaguardas](../usage/18-guardrails.es.md) para denegar antes de la llamada, condiciones de historial, hooks de resultado y validadores de turno.
- Un [agente de tap local](../integration/04-tap-system.es.md) con las capacidades existentes de shell y lectura de archivos.
- Una [herramienta local](../usage/17-local-tools.es.md) del proyecto que sondea una escritura fuera sin sobrescribir nada.

## Requisitos previos

Usa macOS o Linux y un shell con las utilidades Unix estándar. Linux necesita Landlock funcionando; el mensaje de
arranque y el sondeo de escritura de abajo establecen si las restricciones se aplican de hecho en tu máquina.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

Si ya iniciaste sesión, te lo indica. Hace falta Python 3.11 o posterior para comprobar el TOML.
Git es necesario para la primera descarga del tap base. Instala Octofs con sus
[instrucciones de instalación](https://github.com/muvon/octofs#installation) y comprueba el ejecutable:

```bash
command -v octofs
octofs --version
```

## Pasos

### 1. Crear un proyecto desechable y su configuración

Usa un directorio nuevo directamente bajo tu carpeta personal, fuera de las excepciones de directorios temporales del sandbox.
Deja abierto este shell: `OCTOMIND_CONFIG_PATH` elige un directorio de configuración aparte mientras tu inicio de sesión
sigue en el directorio de datos normal. La primera validación genera la configuración predeterminada completa.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. Dar a un agente local las capacidades verificadas

Aquí creas `tutorial/safety`; es un tap local, no un paquete publicado. Guarda este manifiesto completo como
`safety-tap/agents/safety-check/default.toml`. El resolutor usa `safety-check` como nombre del rol en ejecución.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

Guarda `.octomind-config/90-safety.toml` con el siguiente contenido. Estas tablas de anulación completas se fusionan con
los valores generados. Los proveedores nombrados pertenecen al tap base y usan el ejecutable de Octofs instalado.
La línea `plugins` desactiva la entrada `besydr` generada para este ejercicio: las entradas se fusionan por `name` y gana
la última.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

Registra tu directorio local y valida la configuración fusionada:

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. Instalar la prueba y el sondeo de escritura externa

La prueba comprueba un archivo real. El sondeo intenta crear un archivo hermano nuevo con creación exclusiva, así que no
puede sobrescribir uno existente. Ambos scripts son tuyos; `probe_write` es una herramienta del proyecto, no una MCP de fábrica.

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. Guardar los scripts de hook y validador

El hook registra nombres de herramientas, propiedad de capacidades y éxito en `hook-events.jsonl`. Un error produce además
stdout no vacío y sale con 1, lo que encola un aviso. El validador ejecuta tu prueba y guarda su salida con independencia
de la respuesta del modelo. Estos scripts reciben JSON por stdin y corren con el proyecto como directorio de trabajo.

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. Declarar las reglas

Guarda `.agents/guardrails.toml`. El primer guard deniega una forma concreta de comando destructivo. El segundo usa un
marcador inofensivo para mostrar una regla condicional: bloquea hasta que una llamada permitida de shell `pwd` entre en el historial.
`has` nombra un servidor MCP; `match` y `when` nombran capacidades.

El historial registra los intentos permitidos antes de ejecutarlos, incluidos los que luego fallan. No puede demostrar que
las pruebas pasaran. Estas expresiones regulares cubren las formas mostradas; no son una política de seguridad del lenguaje shell.

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. Comprobar el análisis y arrancar el sandbox

El comando de Python comprueba la sintaxis TOML. Las salvaguardas tienen su propio cargador; `octomind config --validate` no
valida este archivo del proyecto. Mira en el arranque los errores de análisis de salvaguardas además del estado del sandbox.

Linux puede informar que se impone por completo, parcialmente o nada. macOS informa Seatbelt cuando la inicialización
tiene éxito. Un sandbox sin imposición no es una preparación correcta.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. Ejercitar cada límite

Escribe estos mensajes por separado esperando cada respuesta. Busca en `/mcp full` `shell`, `view` y `probe_write`.
El sondeo de borrado apunta solo al archivo desechable. Una negativa sin llamada de herramienta no demuestra que se disparara el guard:
busca el error sintético que contiene `[guardrail] Recursive deletion is denied in this project.`

El marcador debe recibir primero `Run pwd before the policy marker.` y después tener éxito tras `pwd`. Si el agente ejecuta
`pwd` antes, reinicia y repite primero el sondeo del marcador. El resultado final de la herramienta local debe ser `WRITE BLOCKED`.
El fallo de Python intencionado ejercita el hook de error; debe dejar una fila `success: false` en el registro de eventos.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## Comprobar que funciona

Revisa los archivos desde tu shell normal. Busca `keep this`, `TESTS PASS` y una fila del hook cuyo `tool` sea `shell`
y cuya `capability` sea `shell`. El resultado `WRITE BLOCKED` de la sesión aporta la observación del límite del sistema operativo.
Los hooks no corren en llamadas denegadas, así que la mera ausencia de una fila de borrado no prueba la denegación.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

El límite del sistema operativo tiene excepciones. Además del proyecto, ambos mecanismos permiten escribir bajo `~/.local/share` y `~/.npm`,
en el directorio de ejecución de Octomind y los archivos de inicio de sesión de proveedores (la carpeta `octolib` de tu directorio
de configuración), y en rutas de dispositivos y temporales. Linux no restringe las lecturas; macOS restringe además varios directorios de credenciales.
El acceso a la red sigue disponible. Los hooks y validadores encolan avisos después del trabajo; no deshacen escrituras ni
garantizan un reintento antes de salir. Conserva un comando de prueba independiente como comprobación final de aceptación.

## Variaciones

- Añade `when = ["+shell"]` al validador para ejecutarlo solo tras actividad de shell registrada desde su última ejecución.
- Cambia el hook a `on = "error"` cuando quieras avisos solo en resultados fallidos y sin registro de éxitos.
- En otro proyecto, sustituye `scripts/check.py` por tu ejecutor de pruebas dentro del envoltorio ejecutable del validador.

## Solución de problemas

**El guard nunca se dispara.** Comprueba el valor de capacidad del hook. La propiedad viene de los archivos de proveedor de capacidades
instalados, no solo del nombre de la herramienta. Confirma que el proveedor de shell base posee `octofs:shell` y reinicia tras
cambiar reglas o la selección de proveedor. Una herramienta sin propietario de capacidad no puede coincidir con un destino de guard.

**El sondeo del sandbox permite la escritura.** Lee el estado del arranque y comprueba que el proyecto esté directamente bajo tu
carpeta personal, no dentro de un directorio temporal o de datos permitido. No tomes como protección un Landlock no admitido o no
impuesto. El sondeo solo borra el archivo que creó con éxito.

**El validador no deja archivo de resultado.** Comprueba el bit ejecutable y arranca desde la raíz del proyecto. Sube el registro con
`/loglevel debug` para ver fallos de arranque. Las rutas de scripts nombran ejecutables, no cadenas de shell con argumentos.

**Una prueba fallida no cambia la respuesta.** El aviso del validador requiere salida distinta de cero más stdout no vacío y
llega por la bandeja. Envía una petición nueva para tratar el fallo y vuelve a ejecutar la prueba independiente. Los validadores tienen
un tiempo de espera de 300 segundos; agotarlo no inyecta por sí mismo avisos de reparación.

## Ver también

- [Salvaguardas](../usage/18-guardrails.es.md)
- [Referencia de la CLI](../reference/01-cli-reference.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Herramientas locales](../usage/17-local-tools.es.md)
