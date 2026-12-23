# Comprobar el resultado antes de aceptar un «hecho»

Prepara una revisión de finalización y comprobaciones ejecutables para que «hecho» signifique que el cambio pedido funciona de verdad antes de aceptar el
resultado del agente.

## El problema

Pides a un agente que arregle un fallo, recibes un mensaje de finalización y luego ejecutas las pruebas tú y descubres que el fallo
sigue ahí. Las tareas largas lo empeoran: el agente pierde de vista requisitos o pasa por alto fallos en un registro
grande. Necesitas una revisión de finalización ligada a tu petición y un ejecutor de pruebas que compruebe los archivos reales.

## Qué vas a preparar

- La comprobación de finalización, el gestor de planes y la condensación de resultados grandes de herramientas en texto plano, que aporta el plugin
  Besydr. Una configuración nueva lista el plugin por defecto; ver [Supervisor](../usage/14-supervisor.es.md) y la
  [mecánica de Besydr](https://besydr.com/docs/mechanics).
- Un [validador de salvaguardas tras el turno](../usage/18-guardrails.es.md) que ejecuta la batería de pruebas.
- Un [rol local](../usage/06-roles.es.md) con un [servidor MCP](../usage/07-mcp-tools.es.md) configurado explícitamente.

## Requisitos previos

Usa macOS o Linux, un shell Unix y Python 3.11 o posterior. Comprueba el binario instalado, el inicio de sesión y Python:

```bash
octomind --version
octomind login
python3 --version
```

Instala Octofs siguiendo sus [instrucciones de instalación](https://github.com/muvon/octofs#installation).
Aporta las herramientas `shell` y `view` que se usan aquí. Comprueba el ejecutable y guarda su ruta en el
entorno; la configuración MCP usa `{{ENV:TUTORIAL_OCTOFS}}` para leer este valor que aportas tú.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## Pasos

### 1. Crear un proyecto que falle

La aplicación debe unir nombre y apellido con un espacio. La implementación inicial omite ese espacio.
La batería de pruebas tiene un caso de nombre completo y otro de nombre único. Autorizarás al agente a cambiar la
aplicación conservando estas aserciones.

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Comprobar que Besydr está conectado

Octomind ya no tiene supervisor integrado: el plugin Besydr hace la comprobación de finalización, el gestor de planes y la
condensación. Una configuración nueva lo lista, así que aquí nada lo activa. Genera una configuración aparte, conservando
tu inicio de sesión normal, y comprueba que lista el plugin:

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

La entrada `besydr` no debe tener `enabled = false`. Si el programa `besydr` no está instalado, Octomind lo descarga en el
primer uso. Besydr lee la clave de OctoHub que guarda `octomind login`, así que no configuras ninguna.

En el archivo de configuración propio de Besydr, la comprobación de finalización (`[gate]`), el gestor de planes (`[plan]`) y la condensación
(`[condense]`) están activados por defecto; ver la [configuración de Besydr](https://besydr.com/docs/configuration). Besydr
además guarda por defecto lecciones de las sesiones; pon ahí `[learning] enabled = false` si quieres dejar este ejercicio fuera de
tu almacén de lecciones.

Guarda `.octomind-config/90-completion.toml`. Las tablas completas de abajo se fusionan con los valores generados.
Este rol usa explícitamente solo el servidor Octofs instalado; no hace falta ningún tap de desarrollo ni instalar otro servidor.

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

### 3. Añadir el ejecutor de pruebas independiente tras el turno

El validador consume su carga JSON, ejecuta la batería real y guarda el código de salida y la salida.
Si falla devuelve stdout no vacío y sale con código distinto de cero para que Octomind encole un mensaje `<validation>`.
Un validador incondicional evita confundir un intento de llamada de shell con una ejecución correcta de pruebas.

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

Guarda `.agents/guardrails.toml`. Este validador es independiente de `[skills].auto_validation` y se ejecuta tras cada
turno del asistente para el rol exacto `completion`.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. Demostrar que el validador detecta el fallo inicial

Llama al ejecutable directamente con un objeto JSON vacío; este script en concreto no necesita campos de la carga.
Debe imprimir el aviso de fallo y devolver el estado 1. El JSON guardado debe tener un `exit_code` distinto de cero.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. Dar al agente un contrato de finalización observable

Arranca el rol configurado e inspecciona las herramientas. La comprobación de finalización de Besydr compara las afirmaciones de finalización
elegibles con tu petición y la evidencia registrada. Puede devolver al agente con una lista de huecos o dejar el turno
sin verificar. No promete que toda frase de finalización escrita por el modelo implique una batería superada.

```bash
octomind run completion
```

Envía las tres líneas en prosa de abajo como una sola petición. La herramienta shell puede editar este archivo; no hace falta herramienta de edición.
Usa `/plan` tras la respuesta para ver el plan que mantiene Besydr, e `/info` para las filas de Besydr. Una reparación pequeña puede
legítimamente no tener plan. `/plan` muestra el plan; no lo crea.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. Inspeccionar la comprobación guardada antes de aceptar

Espera a que termine el turno. El validador de salvaguardas corre tras el mensaje final del asistente y encola el aviso
de fallo para una petición posterior; no convierte de forma síncrona el veredicto de la comprobación de finalización en un veredicto de pruebas.
Si el resultado guardado falla, pide al agente que lo trate explícitamente.

La comprobación de finalización es tan buena como su modelo y no es una revisión de código. Tu requisito explícito de pruebas y el validador
establecen el requisito de ejecución más fuerte de este ejercicio.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. Probar un resultado de diagnóstico más grande

Crea un registro con líneas de estado repetidas y un marcador de fallo. Este ejemplo está muy por encima del umbral de condensación
predeterminado de Besydr, 5,000 tokens estimados, y por debajo del tope duro predeterminado de resultados de herramientas.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Pide la salida completa para que Besydr tenga un candidato a condensar. La condensación necesita un agente que pueda leer archivos (este rol
tiene `view`): Besydr guarda primero el original completo e indica su ruta en el resultado acortado. Conserva literalmente las líneas
necesarias. Puede conservarlo todo; ser candidato no garantiza que la salida se acorte.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## Comprobar que funciona

Ejecuta tú la batería e inspecciona el resultado independiente del validador. Espera que pasen ambas pruebas y que el
`exit_code` guardado sea `0`. Una respuesta correcta a la petición de diagnóstico identifica `worker-17`.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variaciones

- Para trabajo encadenado, pide una implementación, una actualización de compatibilidad y verificación con condiciones de
  aceptación separadas. Besydr decide si un plan es útil; revísalo con `/plan` entre peticiones.
- Cambia `condense.tokens_threshold` o `condense.adaptive` en el archivo de configuración de Besydr y reinicia su servidor
  para que lea el archivo.
- En CI, pasa el prompt de reparación por tubería a `octomind run completion --format plain` y ejecuta `python3 -m unittest -v`
  como siguiente paso de CI. Usa el código de salida del proceso de pruebas como señal de aceptación.

## Solución de problemas

**El agente dice que terminó pero la validación falla.** Lee `validation.json` y envía su fallo como la siguiente petición.
Los reintentos de la comprobación de finalización están acotados (como máximo 3 comprobaciones por turno), y el aviso tras el turno no
retracta la respuesta mostrada. Conserva la prueba independiente.

**No aparece ningún plan.** Planificar es excepcional y lo gestiona Besydr. Una reparación con dos pruebas puede no tener plan. Mira en `/info`
las filas de Besydr y `[plan] enabled` en su configuración en vez de inventar un comando de barra para crear planes.

**No se condensa nada.** Comprueba `condense.tokens_threshold` en la configuración de Besydr (por defecto `5000`), el tamaño real del
resultado y la disponibilidad de `view`. Solo se reducen resultados elegibles de texto plano. Una llamada fallida al condensador o la decisión
de conservar el resultado entero lo dejan intacto.

**El validador nunca se ejecuta.** Verifica el nombre del rol, el directorio de trabajo del proyecto y el bit ejecutable. Usa
`/loglevel debug` para errores de arranque. Los fallos de análisis de salvaguardas descartan las reglas escritas; una validación correcta de la
configuración principal no valida `.agents/guardrails.toml`.

## Ver también

- [Supervisor](../usage/14-supervisor.es.md)
- [Mecánica de Besydr](https://besydr.com/docs/mechanics)
- [Salvaguardas](../usage/18-guardrails.es.md)
- [Roles](../usage/06-roles.es.md)
- [Herramientas MCP](../usage/07-mcp-tools.es.md)
