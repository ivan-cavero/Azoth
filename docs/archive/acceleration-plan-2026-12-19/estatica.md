# Everfall: acelerar consultas estáticas de interoperabilidad

## ¿Qué se puede reutilizar?

### Takeaway
Conservar el proyecto y las referencias de la build del atlas. El corpus completo corresponde a otra versión.

### Cited Findings
- [Atlas, líneas 11–12](../../../docs/archive/meanings-notes.md): 1.460.6033.6024067, SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`. En [su carpeta local](../../../reverse/builds/30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033/) conté 65 archivos C en functions/, 480.379.961 bytes en ghproj/ (azoth.gpr y azoth.rep), xrefmap.json de 11.651.535 bytes y ningún *.sqlite*. [Ghidra local](../../../.azoth/tools/ghidra/) 12.1.4.
- [Build retirada 1.400.6031.6004151](../../../research/docs/DECOMPILATION.md#L13): 423.579 entradas .pdata recuperadas tras reintentos; quedan fuera funciones hoja [documentadas](../../../research/docs/DECOMPILATION.md#L136). [Su corpus-refs.sqlite](../../../reverse/builds/8654f01d324636d9f74f1c793b0cc4a417c3c5fa9847d9913c358ca29e0fdc8e/corpus/corpus-refs.sqlite) ocupa 52.097.024 bytes e indexa referencias del pseudocódigo por VA [namer.py](../../../reverse/tools/type/namer.py#L81).
- [Método local](../../../.agents/skills/everfall-decompile/references/REFERENCE.md): consultar atlas, referencias y resultados previos antes de descompilar una función. [xrefmap.py](../../../reverse/tools/pe/xrefmap.py#L51) valida ruta absoluta, tamaño y mtime_ns; mover el ejecutable puede invalidar la caché.

### Inferences
- Confirmar SHA del ejecutable seleccionado antes de usar direcciones. Si no coincide o falta azoth.rep, parar y diagnosticar la ruta. Evitar importar, regenerar el corpus o copiar direcciones entre versiones.

### Gaps
- No recalculé el SHA del cliente ni abrí el proyecto. El inventario acredita presencia, no vigencia semántica.

## ¿Dónde se pierde tiempo?

### Takeaway
La lectura y conversión del JSON cuesta unos 281 ms por carga en este equipo. Falta medir cuánto pesa dentro de una investigación.

### Cited Findings
- Medición local del 19-12-2026, PowerShell en [F:/Azoth](../../../): Get-CimInstance Win32_Processor y Win32_ComputerSystem, Get-Partition -DriveLetter F | Get-Disk y Get-Volume F: Ryzen 7 5800X3D, 8 núcleos/16 hilos, 31,9 GiB físicos; F: NVMe WDS500G3X0C-00SJG0, 389 GiB libres de 466.
- [Python local 3.14.8](../../../.azoth/python/3.14.8/) con -I -B, un proceso, perf_counter alrededor de [json.loads(cache.read_text(encoding="utf-8"))](../../../reverse/tools/pe/xrefmap.py#L59), liberando el objeto entre muestras: 280.623 destinos. Primera lectura 315,7 ms; siguientes diez en ms: 263,7; 243,7; 278,4; 413,8; 283,2; 271,7; 288,3; 273,0; 318,6; 316,8. Mediana 280,8 ms. Sin vaciar caché del SO. El alias python del shell remitió a Microsoft Store.
- [decomp.py](../../../reverse/tools/corpus/decomp.py#L287) reutiliza el proyecto con -process -noanalysis -readOnly. [Servidor Java](../../../reverse/tools/ghidra/DecompileTargets.java#L64) y [cola Python](../../../reverse/tools/corpus/decomp.py#L452) sondean cada 100 ms. El cronómetro de cola excluye preparación del PE y espera inicial; [la guía](../../../research/docs/DECOMPILATION.md#L75) solo estima segundos por diez funciones.

### Inferences
- Agrupar búsquedas que usan el mismo mapa podría ahorrar unas nueve cargas por diez consultas. Medir aparte el tiempo del proceso completo: el mapa y la cola son rutas distintas.

### Gaps
- Sin medición de JVM, CPU bajo carga, presión de memoria ni consultas completas. No hay evidencia suficiente para recomendar hardware.

## ¿Cómo probar una mejora sin repetir builds?

### Takeaway
Comparar primero los dos modos existentes de Ghidra y medir por separado la reutilización del JSON.

### Cited Findings
- [Ghidra headless](https://raw.githubusercontent.com/NationalSecurityAgency/ghidra/master/Ghidra/RuntimeScripts/support/analyzeHeadlessREADME.md) documenta el procesamiento sin análisis y el descarte de cambios. [DecompInterface](https://ghidra.re/ghidra_docs/api/ghidra/app/decompiler/DecompInterface.html) conserva inicialización por programa. [CLI local](../../../reverse/tools/corpus/decomp.py#L515) acepta --target repetido, --out, --serve y --stop; con servidor detectado encola automáticamente.
- [PyGhidra 12.1.4](https://raw.githubusercontent.com/NationalSecurityAgency/ghidra/Ghidra_12.1.4_build/Ghidra/Features/PyGhidra/src/main/py/README.md) ofrece open_project y program_context. [Capstone](https://www.capstone-engine.org/lang_python.html) ofrece disasm_lite para dirección, tamaño, mnemónico y operandos. [Binary Ninja](https://docs.binary.ninja/dev/concepts.html) guarda análisis en .bndb y puede repetirlo al actualizar versión.

### Inferences
- **0–5 min:** comprobar SHA, proyecto, intérprete del laboratorio y ausencia de servidor ajeno. Elegir una función ya documentada de la misma build. Usar salidas distintas con --out bajo el directorio ignorado de esa build. Sin --recompile ni --rebuild.
- **5–20 min:** A: sin servidor, medir de inicio a salida tres invocaciones de `python ef.py re decompile --target <VA> --out <ruta>`. B: abrir una vez `python ef.py re decompile --serve`, medir hasta listo y repetir las tres peticiones en otra consola; cerrar solo ese servidor con --stop. Repetir en orden B/A si cabe. Registrar primera petición, mediana posterior, máximo, errores, tiempo de cola y RAM pico. Si se agota el presupuesto, registrar muestras incompletas. Comparar rango y comportamiento observado; descartar fallos aunque haya archivo.
- **20–25 min:** diez consultas idénticas por pares al índice, A recargando JSON por consulta, B cargándolo una vez para las diez. Incluir primera carga en ambos totales y exigir coincidencia de todos los resultados.
- **25–30 min:** elegir servidor si apertura + N × mediana B < N × mediana A para el volumen habitual y la evidencia coincide. Si la carga del mapa domina, agrupar consultas primero. Reservar Capstone para instrucciones simples y PyGhidra para un coste residual demostrado de la cola. Aplazar Binary Ninja por la segunda base de análisis. Pedir autorización antes de instalar dependencias.

### Gaps
- Protocolo propuesto, sin ejecutar A/B, cliente ni Ghidra. Sin ganancias verificadas de otras herramientas.
