# Ecualizador de música de MicForge

## Qué hace

Avanzado → **Ecualizador de música** controla diez bandas de una salida de reproducción real mediante Equalizer APO (EAPO). No abre un flujo de audio, no usa loopback, no instala otro cable y no cambia el procesamiento, la configuración ni los presets del micrófono. MicForge no instala, redistribuye ni ejecuta EAPO, que se distribuye por separado bajo GPL.

Los cambios se guardan en una sección independiente `[music]`. El archivo EAPO de MicForge contiene una cabecera y, solo para una salida válida y con el EQ activado, el comando `Device` pegado, `Preamp` y las bandas activas. Auto estima el pico de la respuesta combinada con la topología de los filtros exportados (44,1/48/96/192 kHz); redondea la atenuación hacia arriba a una décima, con límite de −24 dB. No estima la suma con los filtros externos de Peace u otros includes. `Confirmado por el usuario` solo aparece después de la confirmación explícita de la prueba.

## Fase 0: Windows y documentación

- No se encontró EAPO en el registro de 64/32 bits, en las entradas de desinstalación ni en la ruta habitual de este Windows. Sí se comprobó, en el registro real de endpoints, que los GUID de reproducción están bajo `MMDevices\Audio\Render` y que el altavoz Realtek y VB-CABLE tienen identidades distintas.
- La [referencia oficial](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/) documenta `HKLM\SOFTWARE\EqualizerAPO` → `ConfigPath`, el botón del configurador para generar `Device:`, el `Preamp` negativo en dB, `Filter … ON PK … Fc … Hz Gain … dB Q …`, y los shelves centrados `LSC` y `HSC` con Q. El [tutorial oficial](https://sourceforge.net/p/equalizerapo/wiki/Documentation/) sitúa `config.txt` en `C:\Program Files\EqualizerAPO\config` cuando se instala en la ruta predeterminada.
- `icacls` confirmó que Usuarios tiene lectura/ejecución, no modificación, en el `Program Files` de este equipo. La aplicación necesita permiso para crear el temporal, crear el respaldo y reemplazar archivos en la carpeta **real** de EAPO. Una carpeta de AppData no sustituye a `ConfigPath`. La lectura efectiva por el servicio de audio o el proceso que aloja el APO no pudo comprobarse sin instalar EAPO.
- Se acepta una sola línea generada por el configurador con un GUID de reproducción que coincida con la salida seleccionada. No se aceptan comodines `all`, listas de destinos ni líneas adicionales; no se generan comandos para entradas de audio o VB-CABLE. Si un controlador no ofrece una identidad coincidente, no se aplica procesamiento.

## Escritura y recuperación

La edición normal del archivo gestionado se agrupa con 150 ms de debounce. Los reemplazos usan un temporal en la misma carpeta, sincronización y renombrado. `config.txt` solo se modifica tras **Confirmar Include**: se guarda `config.txt.micforge.bak` antes del primer cambio y se añade un único Include al final, sin editar las líneas de Peace u otros archivos. Si ya existe un Include seguido de otras instrucciones, no se activa el archivo desde MicForge hasta que el usuario pueda revisar su posición. Si el sistema deniega la escritura, MicForge intenta copiar la línea y abrir la carpeta; comunica el resultado sin elevar permisos. Los archivos `config.txt` que no sean texto UTF-8 no se reescriben.

**Probar efecto** persiste `pending_restore` y la carpeta detectada antes de aplicar solo `Device` y −15 dB. Tras tres segundos, o al cancelar, restaura y guarda; al arrancar, cerrar o entrar en el hook de pánico se reintenta cualquier restauración pendiente. Si cambió la carpeta de EAPO o se perdió el permiso, la marca se conserva para no tratar una restauración fallida como completada. Un cierre forzado por el sistema puede impedir la restauración inmediata; el siguiente arranque la vuelve a intentar.

## Archivos

| Archivo | Cambio |
|---|---|
| `src/music.rs` | Modelo, filtros, validación de endpoint, Include, reemplazo y recuperación. |
| `src/config/mod.rs` | Sección `[music]` con valores por defecto para configuraciones antiguas. |
| `src/ui/music_ui.rs`, `src/ui/music-eq.slint` | Estado y cola de la integración, controles y prueba de efecto. |
| `src/ui/app.slint`, `src/ui/dropdown.slint`, `src/ui/slider.slint`, `src/ui/mod.rs` | Entrada en Avanzado, overlay existente, estado deshabilitado reutilizable y verificación visual. |
| `src/main.rs`, `src/diagnostics.rs` | Recuperación en arranque, cierre y pánico. |

## Verificación y medición

`cargo fmt --check` y `cargo clippy --locked --all-targets -- -D warnings` sin incidencias. `cargo test --locked`: 81 pruebas aprobadas y 1 ignorada. `cargo build --locked --release` completado. Las pruebas de archivo no instalan EAPO: crean una carpeta temporal aislada y comprueban el primer comando, la salida no válida, filtros omitidos, puntos decimales, preamp auto/manual, migración, preservación de Peace, reemplazo y restauración. Se mantienen las pruebas existentes de cero asignaciones de la cadena de micrófono.

Las [siete capturas de Avanzado](../Capturas/musica/) muestran el perfil Rock a 960×620 con una salida de ejemplo. La falta de EAPO y el botón de prueba inhabilitado reflejan el estado real de este equipo.

### Working Set y CPU en release

A/B en Windows, 960×620, Avanzado abierto, sin audio activo y sin EAPO instalado. Línea base: `micforge-restore.exe`. Tres arranques por binario y tema, alternando el orden; ocho muestras de Working Set cada 500 ms y tiempo de CPU del proceso en esa ventana. La tabla muestra medianas de los arranques. [Muestras completas](../Capturas/musica/recursos-release.json).

| Tema | WS antes (KiB) | WS después, plegado | Δ plegado | WS después, abierto | Δ abierto | CPU antes → plegado → abierto (% de un núcleo) |
|---|---:|---:|---:|---:|---:|---:|
| Aura | 25 520 | 25 812 | +292 | 26 428 | +908 | 0,00 → 0,00 → 0,00 |
| Cyberpunk | 25 904 | 26 140 | +236 | 26 320 | +416 | 0,00 → 0,00 → 0,00 |
| Gamer | 27 232 | 27 448 | +216 | 27 588 | +356 | 0,39 → 0,00 → 0,00 |

El límite de **+300 KB se cumple para las medianas con el panel plegado, no con el panel abierto**. Al abrirlo se crean los diez faders, selectores y textos que el renderer software no necesita mientras está plegado. Dentro del mismo proceso, las medianas de los aumentos al abrir fueron +328, +160 y +72 KiB, respectivamente; el A/B entre procesos también incluye variación de arranque. Una ejecución de Aura superó 32 MiB incluso con el panel plegado, así que el resultado no implica un límite garantizado por arranque. No se aprecia un aumento de CPU en reposo en esta muestra corta; no mide el coste del APO ni del ajuste mientras se arrastran los controles.

## No validado y pasos manuales

1. Instala EAPO desde su sitio oficial por separado. En su configurador, registra únicamente la salida de reproducción elegida, reinicia si lo pide y copia el comando `Device` generado para ella. No selecciones el micrófono ni el cable.
2. Confirma `ConfigPath`, inspecciona los permisos reales de la carpeta y verifica que el APO lea `micforge_music.txt`. Si MicForge no tiene permiso, inspecciona el respaldo y coloca la línea copiada **al final** de `config.txt` con tu editor autorizado. Conserva el nombre de archivo y la ubicación. Si EAPO no recarga, consulta su registro oficial de diagnóstico.
3. En Avanzado selecciona la misma salida y pega el comando. Reproduce audio por esa salida en modo compartido. Ejecuta **Probar efecto**: comprueba la bajada durante tres segundos y la recuperación, también al cancelar, al cerrar y al volver a abrir tras cerrar forzosamente durante la prueba.
4. Valida que las bandas y desactivación afecten solo a esa salida. Prueba un segundo dispositivo, ASIO y modo exclusivo (pueden omitir EAPO), y las mejoras de audio de Windows 11 (deben estar habilitadas). No se probó el comportamiento tras una actualización de Windows o del controlador; revisa si el configurador sigue registrando la salida.
5. Para desactivar, usa el interruptor de MicForge; el archivo se queda solo con la cabecera. Para desinstalar EAPO, usa su propio desinstalador.
