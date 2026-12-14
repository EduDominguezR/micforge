# Informe final de MicForge

Cierre previo al uso diario. No se añadieron funciones; solo correcciones,
mediciones y documentación. Equipo de 8 núcleos lógicos, `Microphone Array
(2- Realtek(R) Audio)` → `CABLE Input (VB-Audio Virtual Cable)`, DPI 125 %.

## 1. Medidor de entrada de Aura

Semántica confirmada en el código de Slint 1.13.1: `A.mix(B, f)` devuelve
`f·A + (1-f)·B`, y el alfa se interpola aparte. El medidor de "Resonancia de
entrada" de `studio-deck.slint` usaba `Theme.panel.mix(black, 0.82)` y
`Theme.panel.mix(black, 0.68)`, que ya son 18 % y 32 % de negro sobre el panel.
Se reescribió como `#000000.mix(Theme.panel, 0.18)` y
`#000000.mix(Theme.panel, 0.32)` para que la intención no dependa de leer el
factor al revés; el color no cambia.

Capturas reales (ventana 1218×822):

| Tema | Panel medido | Medidor arriba | Medidor abajo |
|---|---|---|---|
| Pizarra | `rgb(34,37,46)` | `rgb(29,31,39)` | `rgb(27,30,37)` |
| Cálido | `rgb(225,227,234)` | `rgb(206,206,206)` | `rgb(195,195,195)` |

En Cálido es gris claro, no negro. En Pizarra es oscuro porque el panel lo es,
pero mantiene la separación de 18/32 % que pide el diseño; no hay ningún
`mix(black, 0.82)` que pinte 82 % de negro.

Otras mezclas con negro revisadas: el sombreado de la tecla de Gamer
(`Theme.bg.mix(black, 0.55)` = 45 % de negro) y `aura-accent-ink`
(`accent.mix(black, 0.64)` = 36 % de negro) son oscurecimientos intencionados,
no fondos que deban verse claros. No hay usos de `#ffffff` para aclarar.

## 2. `dist\` final

`dist\` contiene solo `MicForge.exe` y el ZIP/instalador generado. Se movieron
a `..\archivo-dist\` los restos que ningún script genera:
`MicForge-Cable.exe` (8.919.552 B) y `Auditoria-GNU\MicForge.exe` (8.016.384 B).
Se eliminó `dist\vendor\vbcable\`, que estaba vacío.

## 3. ZIP portable y arranque limpio

No hay Inno Setup 6 en este equipo (`ISCC.exe` no existe en Program Files), así
que `tools\crear-instalador.ps1` generó solo el ZIP portable y avisó de dónde
descargar Inno: <https://jrsoftware.org/isdl.php>. Para tener instalador, instala
Inno Setup 6 y repite el script.

| Archivo | Bytes | SHA-256 |
|---|---|---|
| `dist\MicForge.exe` | 10.723.840 | `95D63288D8643D8731846A5D1CF4DDC434D67C72A4744984F100124AA3EF281A` |
| `dist\MicForge-portable.zip` | 4.174.406 | `CDCA2DBCECAD84A99E4980EA1838E9BE5CCCC44D99D2CCFCC5F52BA53BB918FC` |

Prueba de arranque limpio: se descomprimió el ZIP en una carpeta vacía, se lanzó
`MicForge.exe` con el directorio de trabajo en `C:\` y un `APPDATA` recién
creado. La ventana abrió a 1218×822, con las fuentes y texturas correctas de
Pizarra, creó su `config.toml` y no falló. Los recursos se buscan junto al
ejecutable, no en el directorio de trabajo, así que la carpeta `assets` del ZIP
es la que manda.

## 4. Prioridad del hilo de audio y carga sostenida

`src/audio/priority.rs` pide `AvSetMmThreadCharacteristicsW("Pro Audio")` y, si
Windows no lo concede, sube el hilo a `THREAD_PRIORITY_HIGHEST`; al soltarse
revierte ambos. La llamada está en `wasapi.rs`, al principio del hilo
`MicForge DSP`, antes del bucle de proceso (`let _priority = …`), y no toca
ninguna función de DSP: solo cambia la prioridad del hilo que vacía las colas.

Medición: 8 procesos Python quemando un núcleo cada uno (100 % en los 8 lógicos,
mínimo observado 98 %), la app arrancada con `--autostart` y oculta en la
bandeja, 10 min, diagnóstico de colas cada 500 ms (`MICFORGE_METRICS_LOG`,
instrumentación retirada del binario final).

| Hilo de audio | WS | Private | CPU | Descartes cable | Descartes captura | Pausas | Colchón |
|---|---|---|---|---|---|---|---|
| Con MMCSS | 27,88 MiB | 4,37 MiB | 4,73 % | 0 | 0 | 76 | 35 → 40 ms |
| Sin MMCSS | 29,07 MiB | 4,35 MiB | 4,63 % | 0 | 0 | 40 | 35 → 40 ms |

A esta carga no aparece ninguna diferencia: los descartes de cable y captura
quedan en cero en ambos casos, el CPU es el mismo y las pausas de captura
(lecturas vacías, no cortes) no van en la dirección esperada. Conclusión
honesta: MMCSS se aplica y no estorba, pero este ensayo no demuestra una mejora;
no se puede afirmar que arregle nada. El respaldo a `HIGHEST` mantiene el
comportamiento si el servicio de audio no está disponible.

Que la prioridad llega de verdad se comprobó leyendo la prioridad de los hilos
del proceso: con la llamada, uno de los 14 hilos queda con prioridad base 24
(la que asigna MMCSS a "Pro Audio"); sin la llamada, todos quedan en base 8
(normal). El resto de hilos no cambia.

## 5. Colchón adaptativo

Antes solo subía. Ahora:

- Sube de 5 en 5 ms, máximo 40 ms, tras tres descartes de cable o lecturas
  vacías en 10 s (sin cambios).
- Baja 5 ms cuando pasan 30 minutos sin descartes de cable, con mínimo 35 ms.
  Las lecturas vacías sueltas ya no aplazan la bajada; un descarte real sí.
- Un colchón manual por encima de 40 ms se respeta y no se toca.
- La subida no se guarda en la primera sesión: queda en `audio.pending_buffer_ms`
  y solo pasa a `audio.playback_buffer_ms` si vuelve a ocurrir en una segunda
  sesión. `theme::normalize` borra un `pending_buffer_ms` que no sea mayor.

Tests nuevos en `src/audio/buffer.rs` (`lowers_after_thirty_clean_minutes…`,
`a_persisted_raise_can_come_back_down…`, `does_not_oscillate_around_the_floor`,
`respects_a_manual_target_above_forty`) y en `src/config/mod.rs`
(`buffer_raise_persists_only_after_a_second_session`). El test de oscilación
comprueba subida → bajada → subida sin que el valor salte de 40 ni baje de 35.

En las dos sesiones de 10 min bajo carga del punto 4 el colchón empezó en 35 ms
y subió a 40 ms por pausas de captura, sin descartes de cable. La bajada real
necesita media hora limpia y no se ha observado en vivo; queda cubierta por los
tests anteriores. Confirmado que subir no persiste por un descarte aislado: en
esas dos sesiones el archivo quedó en `pending_buffer_ms = 40` y
`playback_buffer_ms = 35`. Falta ver en vivo el paso de pendiente a definitivo
(hace falta una sesión nueva que vuelva a subir; una de 4 min no lo consiguió),
lo cubre el test `buffer_raise_persists_only_after_a_second_session`.

## 6. Los 60 fps con la ventana visible

`SLINT_DEBUG_PERFORMANCE=refresh_lazy,console` imprime cuántas veces se llamó a
`measure_frame_rendered` en el último segundo, es decir, fotogramas dibujados
de verdad, no peticiones de repintado. Con el motor de audio activo el temporizador
de datos va a 33 ms (30 Hz) y el texto a 5 Hz, así que 60 fps solo se explican
por animaciones de Slint corriendo entre tick y tick: los 18 segmentos del
medidor de entrada tenían `animate background { duration: 115ms; }`, que se
reiniciaba en cada actualización y mantenía el lienzo sucio a la frecuencia del
monitor (60 Hz). Se quitó esa animación; el osciloscopio ya se limitaba a 20 fps
(2 ticks de cada 3) y los medidores de Gamer ya estaban cuantizados.

Medición con el motor activo y la ventana visible (la de antes duró 10 min; la
de después, 2 min):

| Versión | fps medios | CPU | WS | Private |
|---|---|---|---|---|
| Antes (10 min, con animación de segmentos) | 60,8 | 16,92 % | 26,56 MiB | 9,81 MiB |
| Después (2 min, sin esa animación) | 40,2 (23–50) | 14,44 % | 26,38 MiB | 9,80 MiB |

Los 60 fps eran redibujos reales: unos 30 por los datos y el resto por las
animaciones reencadenadas. Quitarlas baja 20 fps y 2,5 puntos de CPU sin tocar
la memoria. Los ~40 que quedan son Slint repintando los fotogramas sucios al
ritmo del monitor (la ventana alterna valores de 23 a 50 según el segundo), no el
temporizador de datos, que sigue en 33 ms. No se bajó el medidor a 20 Hz para
recortar los últimos 10 fps: cambiaría el aspecto del medidor sin que nadie lo
haya pedido.

## 7. Ecualizador de música experimental

La vista de música muestra ahora "Ecualizador de música · Experimental" en la
cabecera. No se cambió ningún control ni el comportamiento; solo la etiqueta,
hasta confirmar en un equipo real que Equalizer APO procesa la captura loopback.

## 8. Árbol de git y commits sugeridos

Rama `fix/mute-close-visual`, HEAD `9e2c728`. 28 archivos modificados
(+2.413/−269) y 28 sin seguimiento. No se hizo commit: el entorno de trabajo no
permite escribir en `.git`. El árbol queda listo para revisar y confirmar:
`dist\` y `..\archivo-dist\` no entran (los `.exe` ya estaban ignorados; se
añadió `/dist/*.zip`).

Orden sugerido, con `git add -p` en `app.slint`, `studio-deck.slint` y `ui/mod.rs`
porque tocan varios temas:

1. `feat(setup): detección de cable y asistente de instalación`
   `src/setup.rs`, `src/cable/detection.rs`, `src/cable/{mod,install,download}.rs`,
   parte de `src/main.rs`, `installer/`, `docs/{instalador,prueba-vm}.md`,
   `docs/informe-{autoinstalacion,cierre-setup,verificacion-setup}.md`,
   `Capturas/Cable/`.
2. `feat(music): ecualizador de música marcado como experimental`
   `src/music.rs`, `src/ui/music-eq.slint`, `src/ui/eq-axis.slint`,
   `src/ui/music_ui.rs`, `docs/informe-musica.md`, `Capturas/musica/`,
   `Capturas/eq-presets/`.
3. `feat(ui): temas Pizarra, Cálido, Anime, Noche y Gamer`
   `src/ui/theme.{rs,slint}`, `src/ui/{aero,studio,cyber}-deck.slint`,
   `controls.slint`, `dropdown.slint`, `slider.slint`, `preset_ui.rs`,
   `native.rs`, `teststate.slint`, parte de `app.slint`.
4. `fix(ui): semántica de .mix y contraste del HUD y botones secundarios`
   `app.slint`, `controls.slint`, `theme.rs` (test WCAG y guardián).
5. `perf(ui): medidores sin animación por tick, osciloscopio a 20 fps y texto a 5 Hz`
   `studio-deck.slint`, `ui/mod.rs`, `docs/informe-final.md`.
6. `feat(audio): colchón adaptativo que baja y sube solo tras dos sesiones`
   `src/audio/{buffer,mod,wasapi}.rs`, `src/config/mod.rs`, `README.md`,
   `config.example.toml`.
7. `chore(build): espejo de compilación sin espacios e instalador portable`
   `tools/`, `Cargo.toml`, `versions.toml`, `.gitignore`.
8. `docs: informes de cierre y capturas`
   `docs/*.md` restantes, `Capturas/*`.

## 9. Validación

- `cargo fmt --check`: sin cambios.
- `cargo clippy --all-targets`: sin avisos.
- `cargo test --bin micforge`: 94 pasan, 0 fallan, 1 ignorado (el benchmark de
  throughput, que se lanza a mano). `tests/fonts.rs`: 2 pasan.
  `tests/windows_icons.rs`: 1 pasa.
- Humo del ZIP en carpeta limpia (§3), 2 min visible (§6) y dos sesiones de
  10 min oculto bajo carga (§4).
- Instrumentación de medición retirada del binario final: no queda ninguna
  variable `MICFORGE_METRICS_LOG` ni escritura periódica a disco.

No validado en este equipo, por falta de medios: Discord y OBS reales, bandeja
del sistema automatizada, efecto de Equalizer APO tras actualizar (la captura
loopback de WASAPI sí funciona) e instalación en una VM limpia (no hay ISCC).
