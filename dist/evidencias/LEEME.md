# Evidencia local de MicForge

Este directorio no sustituye los artefactos publicados. `publicacion-conservada.sha256` identifica los tres archivos anteriores que se mantuvieron intactos.

- `tests-*.txt`, `binarios.sha256`, `scan-*.txt`: resultados y escaneos de los ejecutables exactos de prueba. Las pruebas de interfaz usan Slint sin ventana nativa; las de audio usan señales sintéticas.
- `goertzel.txt`: medición comparativa GNU debug. No es una medida de memoria ni de CPU del candidato en reposo.
- `defender-paquetes-*.txt`: escaneos y `DetectionID` de las muestras oficiales. `defender-antes.txt` y `defender-despues.txt` corresponden a las pruebas.
- `empaquetado-fixture.*`: comprobación del script usando como entrada una copia del ejecutable publicado, sin ejecutarla. Estos hashes identifican la prueba de empaquetado, no el candidato.
- `candidato-inicial-GNU.*`, `scan-candidato.txt` y `fuentes-contra-espejo.txt`: ubicación, sumas, escaneo y extracción del candidato GNU local.
- `toolchain-msvc.txt`: resolución de las herramientas x64 y enlace de un programa mínimo.
- `estado-real-solo-lectura.txt`: verificación de la configuración mediante SHA-256 y lectura del registro, sin cambiar la instalación.
- `estado-real-final.txt` y `limpieza.txt`: comparación final, rutas de prueba retiradas y medición de C: 120 s después.
