# MicForge: informe técnico del candidato

## Ronda 2: estado de validación

**Publicación bloqueada.** El candidato supera el techo de RAM de trabajo y no completó los escenarios con audio activo. El EXE y los ZIP publicados siguen siendo los de la ronda anterior. El árbol de ronda 2 arrancó en `0112472`; la configuración real y los tres artefactos publicados conservaron sus sumas de partida.

### Aislamiento y correcciones del usuario

- `--aislado` bloquea la sincronización con la clave Run, las escrituras y restauraciones de APO, la instalación elevada y el reinicio. Se comprobaron el análisis de argumentos y las escrituras sobre un fixture: con la bandera se rechazaron; sin la bandera se añadió el `Include` correctamente. No se ejecutó la interfaz real sin la bandera.
- Se corrigió un falso diagnóstico de VB-CABLE. Antes se tomaba el nivel del micrófono al pulsar el botón, fuera de la ventana de captura. Ahora se comparan los niveles de entrada, salida DSP y captura durante la ventana. Si el DSP no entrega señal, el aviso indica que revise el silencio y la puerta de ruido. Si el cable recibe señal, el diagnóstico la reconoce aunque no hubiera voz al pulsar el botón. El ensayo con niveles sintéticos pasó; la entrega de voz del equipo no se verificó.
- Se retiró «Comprobar» de Equalizer APO. Al abrir el panel o cambiar la salida, se comprueban el registro y el perfil aplicado sin reproducir tonos. El estado comunica que no se midió el efecto real. La prueba headless confirmó un estado listo sin botón.

### Instaladores

Ambos permanecen desactivados. Para VB-CABLE se sustituyó la búsqueda por fecha por un GUID, con extracción protegida basada en el ZIP fijado y cotejo de todos los hashes antes de la ejecución. Pasaron las pruebas de inventario cambiado, ID inválido, extracción y cancelación simulada. Sigue pendiente la prueba de confianza del propio auxiliar elevado en el canal portable. El instalador oficial de Equalizer APO carece de firma y la inspección estática no estableció un registro por CLI soportado.

| Muestra descargada | SHA-256 |
|---|---|
| Pack 45, ZIP de `download.vb-audio.com` | `b950e39f01af1d04ea623c8f6d8eb9b6ea5c477c637295fabf20631c85116bfb` |
| `VBCABLE_Setup_x64.exe`, Authenticode `Valid` | `734c35dfa6d98f48782a451633ceb471166ec70d60482fd89a1123d0ee3c4f41` |
| DER del firmante `BUREL VINCENT Entrepreneur individuel` | `6c37d5dda6b7e880b38339e233689c302e7d26ccfdac019b3c3f4bd16330a794` |
| Equalizer APO 1.4.2 desde SourceForge, `NotSigned` | `7403be7427bbe1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa` |

Defender no reportó amenazas en las muestras ni cambió los 13 `DetectionID`. No se ejecutó ningún instalador, auxiliar, selector de dispositivos ni reinicio.

### Ensayos y compuertas

- GNU y MSVC x64 con `--locked`: cada uno aprobó 130 pruebas unitarias y headless, 2 de fuentes y 1 de iconos; 3 ignoradas. El perfil de pruebas usa `panic=unwind`. Pasaron Clippy con `-D warnings`, formato y revisión de texto. Los EXE exactos se escanearon antes de ejecutarlos.
- La [revisión FFI](docs/auditoria.md) enumera los contratos de propiedad y cierre. El formato de mezcla se libera aún si falla la captura; los paquetes truncados se rechazan sin `unwrap`. La prueba acústica sigue siendo manual. No se dividieron los módulos sin una medición que lo justifique.
- Goertzel GNU optimizado (`opt-level=s`, LTO), mediana de tres tandas por ruta de 10.000 tramas: 2.077.819 µs antes y 1.461.903 µs con precálculo. No es una medición de CPU o RAM del proceso completo.
- Arranque debug aislado, minimizado y fuera del árbol: primer plano sin cambio en la muestra, cierre de 44 ms desde la petición, código 0. Creó TOML temporal con `false`, `false` y 35 ms; no escribió junto al EXE. En una muestra: 55.537.664 B de conjunto de trabajo, 10.240.000 B privados, 231 handles, 8 hilos, 16 USER y 16 GDI. No se usa la muestra debug para decidir el presupuesto de memoria de release.
- MSVC x64 enlazó un primer release sin manifiesto explícito. El release posterior, compilado desde el ZIP de fuentes, contiene `asInvoker` y `VERSIONINFO`. La inspección del binario confirmó la ausencia del aviso antiguo del cable, la etiqueta «Experimental» y la cadena de latencia fija. El EXE con manifiesto explícito se usó en las ventanas A/B.
- Las seis ventanas A/B de 180 s fueron válidas: tres para la base `dff0813` y tres para el candidato. CPU mediana: 0,01845 % y 0,01844 % del equipo. RAM de trabajo mediana entre ventanas: 25.808.896 y 25.800.704 B. El pico del candidato, 33.484.800 B, supera el techo de 25,67 MB. [Mediciones por ventana](docs/mediciones/2026-12-29-ronda-2.md).
- El candidato permaneció 900 s minimizado con el motor apagado y terminó con código 0. Consumo medio de CPU: 0,0156 %; pico de RAM de trabajo: 25.878.528 B. No se observó crecimiento sostenido en los contadores ni eventos de error del EXE. Falta el soak mixto con el motor activo.
- El portable extraído arrancó con `--aislado` fuera del árbol, creó el TOML temporal con `false`, `false` y 35 ms y cerró con código 0. Defender escaneó el EXE y los dos ZIP; los 13 `DetectionID` se conservaron. Los ZIP se entregan bajo `dist/evidencias/ronda2/candidato-no-publicado/`.

### Campaña Windows

| Charter | Estado y evidencia |
|---|---|
| 1. Endpoints y audio | **PARCIAL.** Detección al arrancar y prueba sintética del diagnóstico. Sin señal real de voz ni ensayo de todos los formatos de WASAPI. |
| 2. Minimización y bandeja | **PARCIAL.** Soak de 900 s con ventana minimizada y motor apagado. No cubre la permanencia en bandeja con motor activo. |
| 3. Comportamiento de ventana | **PARCIAL.** Arranque y cierre aislados; faltan ajuste a bordes, maximización y matriz nativa por tema. |
| 4. Presión y rutas difíciles | **PARCIAL.** Arranque y cierre nativos preservaron byte a byte un TOML inválido en ruta Unicode. No hubo prueba de presión durante el funcionamiento del motor. |
| 5. Caída y restauración | **SIMULADO.** Restauración de configuración de APO y manejo de temporales mediante fixtures de la suite; no se mató un motor activo. |
| 6. Instancia única y Unicode | **PARCIAL.** Tres arranques y cierres con TOML aislado en ruta con espacios y `ñ`; el segundo proceso propio salió con código 0 sin tocar ni restaurar la primera instancia. Falta el ensayo de permisos. |
| 7. Arranques y cierres | **VERIFICADO con motor apagado.** 100 cierres debug y 300 cierres release aislados, todos con código 0. Medianas release: 154,17 ms de inicio y 31,12 ms para cerrar. |
| 8. Cambios de dispositivos | **SIMULADO.** Generación de escaneo vencida, selección posterior y reconexión con reloj simulado. Suspensión y reanudación reales fuera de la autorización. |
| 9. Interacciones | **SIMULADO.** Pruebas de reentrada y estado de APO sin botón. No cubren una campaña nativa de controles y arrastre. |
| 10. Soak mixto | **PENDIENTE.** Sin 900 s de actividad mixta sobre un portable aislado con señal de prueba. |
| 11. Coexistencia | **NO VERIFICADA.** No se modificaron ni se enviaron señales a otras apps de audio. |
| 12. Eventos | **PARCIAL.** No se encontraron eventos Application 1000/1001/1002 del ejecutable propio durante los ciclos debug y release ni durante el soak de reposo. |

La evidencia de ronda 2 está en `dist/evidencias/ronda2`, incluidos los hashes de los ZIP preparados, el cotejo de lo publicado y la medición final de C:. Los resultados siguientes corresponden a la ronda 1.

## Ronda 1: histórico

**Candidato GNU preparado; publicación bloqueada.** Los artefactos anteriores siguen en `dist`. Pasaron la compilación, las comprobaciones de los ZIP y las pruebas sin ventana nativa; quedan pendientes las pruebas obligatorias de estabilidad y reposo reales. El [libro de pendientes](docs/pendientes-auditoria.md) recoge los resultados y los bloqueos.

## Línea base y protección de datos

- Rama `fix/mute-close-visual`, base `95d55c6f39c8bc983c6bd70997b90fafc8c2f214`. GNU en el espejo unidireccional `C:\mfbuild\work`: 116 pruebas unitarias, dos de fuentes y una de iconos superadas, dos ignoradas.
- Estado, diff y hashes previos en `%TEMP%\opencode\micforge\wip-backup` (inicio `20261229-181341`, reanudación `20261229-184814`). SHA-256 de la configuración real al reanudar: `605A3D3D98BE9CA8662E6B8828015DEB7FC437302C4B7F183758B26CA10C1674`.
- El portable publicado conserva SHA-256 `8E8E0B82DF9983EC39EDB964100EF232A51BFAE80BD6C58D197E0C7B40B600BB`. El ZIP de fuentes anterior omitía `.cargo/config.toml`; la preparación nueva sí lo incluye. `VsDevCmd.bat` resolvió `cl.exe`, `link.exe` y `rc.exe` para x64, Rust enlazó un programa mínimo con CRT estático y MicForge pasó `cargo check` para MSVC x64. No se enlazó ni se ejecutó un release MSVC.

## Cambios del candidato

El asistente abre después de la detección inicial cuando falta algún componente. «Ahora no» guarda la decisión; «Configurar componentes» lo reabre. La comprobación corre fuera de la interfaz y no modifica las preferencias de inicio de audio o reconexión. Se mantienen `false`, `false` y 35 ms como valores de fábrica. El buffer adaptativo conserva su regla de producto de 30 minutos.

Ambas instalaciones automáticas están desactivadas. La [revisión de los instaladores](docs/vb-cable-seguridad.md) recoge los motivos, los hashes y los seis escaneos sin amenazas. No cambió ninguno de los 13 `DetectionID`. La exención de una VM limpia no cubre las puertas offline de VB-CABLE. El asistente comprueba el registro de la salida de Equalizer APO por lectura; se retiró la etiqueta del panel, el README y el LEEME.

El cierre del worker DSP usa el handle del hilo con espera acotada en lugar de crear un hilo auxiliar. El arranque conserva la salida seleccionada durante la enumeración. La reconexión respeta la preferencia apagada y mantiene las demoras 2, 5, 10 y 30 s. El indicador de latencia sigue siendo una estimación; una señal sintética solo permite comprobar las demoras internas del DSP.

## Resultados medidos

GNU debug en Windows 11, comprobación final: **124 pruebas unitarias y headless, 2 de fuentes y 1 de iconos aprobadas**, 3 ignoradas por defecto. Formato, revisión de texto y Clippy con `-D warnings` también pasaron. Un benchmark ignorado se ejecutó aparte. Defender escaneó los tres EXE exactos antes de ejecutarlos y conservó los mismos 13 `DetectionID` después. Los registros están en `dist/evidencias`.

- Goertzel: igualdad con la ruta previa para silencio, impulso y dos tonos. Tres muestras por ruta, 2.000 tramas por muestra. Medianas: 838.557 µs antes, 704.037 µs con coeficientes precalculados (16,0 % menos en este ensayo debug).
- El impulso sintético reprodujo 624 muestras (13 ms) y 1.632 muestras (34 ms) de demora DSP para dos combinaciones de gate y limitador. Las cifras excluyen colas, WASAPI y trayecto acústico.
- Los ensayos con reloj simulado cubren la reconexión y los 30 minutos de producto del buffer adaptativo. Las pruebas headless verifican la selección ante resultados de escaneo atrasados y guardan la decisión del asistente en un archivo de prueba.

## Distribución y comprobaciones abiertas

Los ZIP y `SHA256SUMS.txt` están en `%TEMP%\opencode\micforge\candidato-20261229-191919-061-16952`. El portable incluye el EXE, `config.example.toml`, el LEEME bilingüe y diez textos de licencia de fuentes, verificados byte a byte. El ZIP de fuentes contiene `.cargo/config.toml`; se extrajo y sus 110 entradas de compilación coincidieron con el espejo. `cargo metadata --locked --offline --no-deps` leyó la extracción correctamente.

La compilación GNU release en `C:\mfbuild\work` terminó en 14 min 10 s. Su EXE tiene SHA-256 `A2B686561A299B7382132E631B76963FD26BCDBF05D78A3CFA1B52316ED2D630`. Defender no encontró amenazas en el EXE ni en el portable y no cambió ningún `DetectionID`. El ajuste posterior de Clippy solo cambió el inicializador de una prueba; se comprobó con `-D warnings`. Se cancelaron las compilaciones de release redundantes después de conservar el binario compilado y verificado.

La configuración temporal solo cambia la ruta TOML. La versión publicada sincroniza el valor de MicForge en la clave real de inicio de Windows y puede escribir en la instalación real de Equalizer APO al recibir foco. Por eso no se ejecutó la comparación real de tres ventanas de 180 s intercaladas por binario ni los soaks de 900 s. Tampoco se lanzó el candidato en modo normal.

Instalación, desinstalación, UAC y reinicio reales, procesamiento con Equalizer APO, latencia acústica, Windows 10 y cambios físicos de dispositivos o pantallas: **NO VERIFICADOS**.

## Limpieza y preservación

Solo se retiraron las dos extracciones regenerables usadas para verificar las fuentes. C: registró 24,89 GiB libres al inicio de la ronda y un mínimo observado de 23.147.859.968 B. Inmediatamente antes de limpiar: 23.261.601.792 B; a los 120,83 s: 23.263.674.368 B. No quedaron procesos de MicForge ni de los instaladores o el selector. La configuración real de MicForge conservó su SHA-256; la de Equalizer APO y el estado de autoinicio observado tampoco cambiaron. Datos en `dist/evidencias/limpieza.txt` y `dist/evidencias/estado-real-final.txt`.

Commits locales de código y empaquetado: `56ad21a` y `e7da81d`. Sin push.
