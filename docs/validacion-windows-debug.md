# Validación del debug GNU en Windows

Prueba del código de `3727a33` en la sesión de Windows, con un `APPDATA` aislado por proceso. Micrófono: razer (Realtek). Salida: CABLE Input. Monitor apagado. No se abrió CABLE Output ni se escribió en el perfil real.

- Mute: 20 clics y 20 atajos Ctrl+Mayús+M con el motor detenido; la misma secuencia con el motor procesando. Cada acción produjo un registro `applied=true` con el origen y estado esperados, y el título alternó entre normal y silenciado. Las dos capturas del medidor ilustran los estados. La señal enviada al cable no se midió: el medidor es de entrada.
- Presets: se aplicaron los siete presets de micrófono de fábrica con el motor activo. El perfil **Voz clara** y sus ganancias `[-3, -2, 0, 2.5, 1.5]` se conservaron en la UI y la configuración aislada.
- Navegación: a DPI 120 (125 %), se probaron áreas cliente de 1025×675 y 1200×775 píxeles, equivalentes a 820×540 y 960×620 lógicos. La rueda y Tab desplazaron Avanzado en ambos tamaños. En el gestor de Presets, Tab mostró el foco y el contenido normal cabía sin barra; la rueda no tenía recorrido en ese estado. Se cambió de Aura Pizarra a Cyberpunk Night City y a Edgerunners con audio activo.
- Bandeja en el binario original: la X con «Cerrar a bandeja» activado dejó la ventana visible tanto con mute como sin él. El log registró `fallo al crear bandeja`. El PE contenía el manifiesto pero no los grupos de iconos 1 y 2; `LoadImageW` devolvió 1813 (tipo de recurso ausente). GNU había creado `resource.o` con la sección `.rsrc`, pero sus iconos no llegaron al EXE original.
- Salida sin bandeja en el binario original: con el motor activo, la X sin mute terminó en 742 ms y Alt+F4 con mute en 221 ms (desde la llamada del controlador de prueba, incluido el envío de la entrada). `Get-Process` confirmó que ambos procesos desaparecieron. El tiempo interno de apagado registrado por MicForge fue de 66 y 77 ms, respectivamente.

## Aislamiento del fallo de bandeja

Un segundo debug GNU enlazó directamente el `resource.o` existente mediante `cargo rustc` y `-C link-arg=…`, sin modificar el código ni compilar release. El PE resultante sí incluyó los grupos de iconos. Con ese binario, Windows registró el icono y el cierre a bandeja ocultó la ventana. La sesión situó el icono fuera del área visible de la pantalla, por lo que se abrió el menú con el mensaje nativo de la bandeja y se pulsó **Salir** con el ratón. Esto comprueba el menú y su acción, no un clic físico en el icono de la shell.

| Acción | Sin mute | Con mute |
| --- | ---: | ---: |
| X, salida sin bandeja | 228 ms | 399 ms |
| Alt+F4, salida sin bandeja | 370 ms | 386 ms |
| X, con bandeja (ocultación) | 137 ms | 174 ms |
| Salir tras la X | 124 ms | 149 ms |
| Alt+F4, con bandeja (ocultación) | 307 ms | 309 ms |
| Salir tras Alt+F4 | 118 ms | 121 ms |

La ocultación conservó el proceso por diseño. Las salidas se confirmaron por PID con `Get-Process`. No apareció un `crash.log` aislado ni se registró un timeout de apagado.

## Corrección en la compilación habitual

`build.rs` enlaza `resource.o` directamente al binario de Windows GNU después de que `winres` lo genere. La ruta MSVC y los disparadores de recompilación de los iconos no cambian. `tests/windows_icons.rs` abre el EXE como datos y falla si falta el grupo de iconos 1 o el 2; no inicia la aplicación ni necesita nuevas características de `windows`.

El debug normal, sin argumentos extra de enlazado, contiene exactamente los grupos 1 y 2 según `objdump -p`. Pasaron `cargo check --locked`, el chequeo de formato, Clippy con `-D warnings`, la prueba específica de iconos y la suite completa: 65 aprobadas, ninguna fallida y una ignorada. El enlazador no informó duplicados ni advertencias.

Con `APPDATA` aislado y «Cerrar a bandeja» activo, la X ocultó la ventana en 36 ms y Alt+F4 en 124 ms. En ambos casos el proceso siguió vivo. «Salir» cerró el proceso en 63 ms mediante clic sobre el icono y selección del menú tras la X, y en 87 ms al abrir el menú por el callback nativo tras Alt+F4. `Get-Process` confirmó ambas salidas.

Al abrir «Mostrar iconos ocultos», la bandeja expuso primero `MicForge` y luego `MicForge · silenciado` tras Ctrl+Mayús+M. Las dos capturas completas difieren también en los píxeles del icono. Evidencia: `C:\mfbuild\validacion-win\icono-gnu-normal.png` y `C:\mfbuild\validacion-win\icono-gnu-silenciado.png`.

## Salida de VB-CABLE con mute

Ruta: razer → MicForge (debug GNU, `APPDATA` aislado, monitor apagado) → CABLE Input. Una sonda WASAPI externa, compilada con CPAL de la caché, leyó CABLE Output sin guardar audio. La sonda calculó el RMS y el pico absoluto a escala completa durante cinco segundos. Cuando se indica, se descartó un segundo inicial de captura.

| Pasada de 5 s | RMS (dBFS) | Pico (dBFS) |
| --- | ---: | ---: |
| Primer ensayo con mute, sin descarte | −76,22 | No registrado |
| Mute estable, con descarte | −∞ | −∞ (todas las muestras fueron cero) |
| Voz sin mute, con descarte | −21,80 | −7,87 |
| Cable sin MicForge, con descarte | −∞ | −∞ |
| Cable vaciado y motor arrancado ya silenciado, sin descarte | −117,17 | −63,36 |

En el último ensayo, la única ventana de 1 ms con señal empezó a los 48 ms de captura. Es una observación de arranque: cumple el umbral RMS de −80 dBFS y el transitorio se observó aun después de vaciar el cable. El resultado no permite atribuirlo a audio previo en el búfer de CABLE ni identificar qué componente lo generó. Si se investiga, el primer punto de inspección es la apertura y el cebado de la cola y del remuestreador de salida en [`wasapi.rs`](../src/audio/wasapi.rs#L461), y el orden de inicio de los streams en [`Engine::start`](../src/audio/wasapi.rs#L509). El trabajador llama a `sync_mute` antes de procesar el primer bloque, y el DSP aplica la ganancia final después del limitador; no hay evidencia de que el primer bloque se haya procesado antes de esa sincronización. No se modificaron audio, DSP ni mute.

### Cinco ciclos durante 10 s de voz

El registro confirmó las diez órdenes. La sonda calculó niveles y máximos de `|x[n] − x[n−1]|` por canal en ventanas de 1 ms. La tabla muestra el máximo de los 20 ms centrados en el cambio de nivel detectado y, como referencia, los 20 ms inmediatamente anteriores. El retardo es una estimación desde la orden hasta el cambio de nivel en CABLE Output, no una medición perceptual. En cuatro órdenes la voz no permitió aislar el cambio con el criterio de umbral. El controlador de esta pasada no conservó el RMS ni el pico global de los 10 s.

| Orden (ms) | Estado | Retardo estimado (ms) | Salto máximo (FS) | Salto previo (FS) |
| ---: | --- | ---: | ---: | ---: |
| 2050 | Mute | 244 | 0,041222 | 0,054386 |
| 2701 | Activo | 146 | 0,000500 | 0 |
| 3351 | Mute | 223 | 0,022110 | 0,042507 |
| 4001 | Activo | No aislado | n/d | n/d |
| 4650 | Mute | No aislado | n/d | n/d |
| 5301 | Activo | 142 | 0 | 0 |
| 5950 | Mute | 274 | 0,017284 | 0,029453 |
| 6601 | Activo | 141 | 0 | 0 |
| 7251 | Mute | No aislado | n/d | n/d |
| 7900 | Activo | No aislado | n/d | n/d |

El salto bruto máximo supera el escalón teórico de **ganancia** (`1/480 ≈ 0,002083`), pero las dos magnitudes no son equivalentes: el salto de salida incluye la variación normal de la voz. En los tres cierres detectados fue menor que en la ventana previa. No se verificó la linealidad muestra a muestra de la envolvente en la salida ni se realizó una prueba de escucha, por lo que esta pasada no confirma ni descarta clics. Solo se conservaron métricas de RMS, pico, diferencias entre muestras y tiempo.

Los resultados y capturas locales se guardan en `C:\mfbuild\validacion-win`. El `crash.log` del perfil real no existía en la consulta de solo lectura.
