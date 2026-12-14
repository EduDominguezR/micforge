# Comprobar: crash por reentrada, «Solución de problemas» y arranque

Fecha: 13/12/2026. Proyecto: `C:\Users\reyes\OneDrive\Documentos\Proyecto
predeterminado\MicForge`. No se tocó el camino del micrófono ni el DSP; los
textos de UI siguen en español.

## BUG 1 — «Comprobar» cerraba la aplicación

### Cadena exacta (sin conjeturas)

`%APPDATA%\MicForge\logs\crash.log` decía
`RefCell already mutably borrowed — src\ui\music_ui.rs:459:25`.
Al abrir el código, la cadena es:

1. Clic en «Comprobar» → `StudioButton.clicked` → `root.action(10, …)` en
   `music-eq.slint` → callback `music-action` de `app.slint`.
2. El manejador en `music_ui.rs::attach` difiere el trabajo con
   `Timer::single_shot(Duration::ZERO, …)` y dentro toma
   `let mut app = state.borrow_mut()` y `let mut view = session.borrow_mut()`.
3. Con ambos préstamos abiertos ejecuta `match action`, y en la rama `10`
   llama a `start_check(&ui, &state, &session, &effect)`.
4. `start_check` empieza (línea 459) con `let app = state.borrow()`: el
   mismo `RefCell<State>` ya está prestado mutablemente → panic.
5. `panic = abort` en release → el proceso muere antes de pintar nada. El
   hilo de medición nunca llegó a crearse.

Es la misma clase que el crash del selector de tema: retener un préstamo
`RefCell` mientras se llama a código que (directa o indirectamente) vuelve
a pedir el mismo préstamo. El harness anterior midió 15,47 dB sin ejercitar
esta ruta con el estado UI compartido.

### Corrección estructural (`src/ui/music_ui.rs`)

- El callback `on_music_action` **solo encola** `Msg` en una cola
  (`VecDeque`, préstamo brevísimo, sin tocar Slint).
- Un único drenaje por `Timer::single_shot(ZERO)` procesa los mensajes:
  fase con préstamos solo para mutar estado y calcular una `MusicView`
  (`snapshot`, valores planos), **suelta los préstamos** y después pinta
  (`render`). Nunca se llama a `ui.set_*`, `invoke_*` ni a modelos con un
  préstamo retenido.
- Si el estado está ocupado, el mensaje se reencola con reintentos acotados
  (20 en el drenaje, 10 en los guardados diferidos y en el inicio de la
  comprobación) y una línea de registro al rendirse
  (`EQ música: … descartado tras N reintentos: estado ocupado`).
- Sin `unwrap` sobre manejadores de UI (se trabaja con `Weak::upgrade` y
  `try_borrow_mut`).

### Defensa en profundidad: proceso hijo

La medición ya no corre en un hilo de este proceso:

- El padre valida (Device válido y registrado, escritura), marca
  `pending_restore = true` + `restore_dir` y **guarda la config antes de
  lanzar** el hijo. Así, si este proceso muere a mitad, el arranque restaura
  (`music::recover_logged`).
- Lanza `micforge.exe --music-check <device-guid> <salida>` con los ajustes
  por stdin (TOML) y lee el resultado por stdout
  (`MUSIC_CHECK_OK applied|notvisible <dB>`, `MUSIC_CHECK_CANCELLED`,
  `MUSIC_CHECK_ERR <motivo>`). El hijo escribe los `Preamp` de prueba y
  restaura el archivo gestionado al terminar (`music::verify`).
- Un hilo vigilante mata al hijo a los **15 s** o al cancelar
  (`AtomicBool`, sondeo cada 50 ms). Un timer de 100 ms recoge el resultado,
  lo aplica (`settle`) y **restaura siempre** con
  `settle_and_restore` → `music::restore` (éxito, fallo, cancelación o
  crash del hijo). En fallo la UI muestra
  `La comprobación falló: <motivo>` y sigue viva.
- Al cerrar la ventana, `perform_shutdown` llama a
  `music_ui::cancel_running_check()` y después restaura
  (`restore_on_close`), antes de parar el motor.
- Conflicto con el motor: el hijo usa captura loopback en modo compartido
  (`AUDCLNT_SHAREMODE_SHARED`) y salida cpal compartida, igual que antes;
  puede coexistir con los streams propios de MicForge sobre el mismo
  dispositivo (verificado con el motor en marcha, abajo).

### Auditoría de la misma clase en todo `src/ui`

| # | Sitio | Hallazgo | Corrección |
|---|---|---|---|
| 1 | `music_ui.rs` manejador `music-action` | `borrow_mut` de `State` y `Session` retenidos durante todo el `match`, incluidos `show()`/`handoff()`/`apply()` (setters) y `start_check` | Reescrito: cola + drenaje + `snapshot`/`render` sin préstamos |
| 2 | `music_ui.rs::start_check` (temporizador de finalización) | `session.borrow_mut()` retenido al llamar a `show()` y `state.borrow()` dentro | Sustituido por el vigilante + timer de resultados con `settle_and_restore` y pintado tras soltar |
| 3 | `music_ui.rs` timers diferidos (acciones 9, 18 y cola) | `state.borrow()`/`borrow_mut()` retenidos al llamar a `show()` (en la 18 incluso varios `borrow()` anidados) | `deferred_save` / `apply_deferred` / `confirm_then_check`: calculan, sueltan, pintan; reintentos acotados con log |
| 4 | `music_ui.rs::resync` | `session.borrow_mut()` retenido durante `show()`; se invoca desde `reactivate_state` con la guarda de macros tomada | Calcula la vista, suelta la sesión y pinta; si la sesión está ocupada, vuelve sin tocar la UI |
| 5 | `music_ui.rs::attach` | `sync_default(&mut state.borrow_mut())` (temporal, solo en arranque) | `try_borrow_mut` sin panic |
| 6 | `mod.rs` macro `callback!` | La guarda `try_borrow_mut` se retiene durante los cuerpos (setters); si un setter reentraba, el reintento diferido era **uno solo** y la acción se perdía en silencio | `defer_state_callback`: reintentos acotados (10, retardo cero) y línea de registro al rendirse |
| 7 | `mod.rs::apply_pending` | `try_borrow()` retenido mientras `refresh_presets` llamaba a setters | `presets_view()` calcula una vista plana con el préstamo y `render_presets()` pinta tras soltarlo |
| 8 | `mod.rs` timer principal (33 ms) y timer de salud (500 ms) | `try_borrow_mut()` con `return` si está ocupado | Sin cambios: es acotado por naturaleza (el siguiente tick reintenta) y no retiene el préstamo al tocar la UI |
| 9 | `mod.rs::frame` / `check_engine` y métodos de `State` | `&mut self` retenido durante setters; una reentrada síncrona ahora queda diferida por la macro (punto 6) | Sin cambios estructurales; cubierto por la corrección 6 |
| 10 | `preset_ui.rs` (`apply_preset`, `edit_extra`, `preset_action`) | `&mut self` retenido durante setters y `set_row_data` de modelos | Igual que el punto 9: la reentrada queda diferida y acotada |
| 11 | `native.rs::window_proc` | `STUDIO.borrow()` retenido durante `upgrade_in_event_loop(...)`; `current_muted` leía `PARAMS` mientras consultaba la UI | Se clona el `Weak` fuera del préstamo antes de registrar el cierre |
| 12 | `setup.rs` / cable (`on_open_guide`, instalación) | Sin `RefCell` de UI retenidos: lease + hilo propio, estado por `upgrade_in_event_loop` | Sin cambios |
| 13 | Cola de tema (`queue_pending`) | Ya era el patrón correcto (`try_borrow_mut`, reintentos acotados, log) | Sin cambios |
| 14 | `sync_tray_mute` / `save_nonblocking` | `try_borrow_mut` con reintentos acotados ya existentes; el de bandeja toca API nativa, no Slint | Sin cambios |

## BUG 2 — «Solución de problemas» parecía muerta

Dos causas simultáneas:

1. **Forzado en estados no listos.** La vista se calculaba como
   `troubleshooting: session.troubleshooting || need != Need::Ready`. En
   cualquier estado distinto de «listo», el bloque se forzaba visible y el
   botón decía siempre «Ocultar detalles»; pulsarlo alternaba el flag pero
   el OR lo mantenía visible: un toggle muerto.
2. **Bloque fuera de la vista.** En estado listo el toggle sí funcionaba,
   pero el bloque se dibujaba tras la fila «Seguir el dispositivo
   predeterminado», ~250 px bajo la línea de estado y tras el pliegue del
   `Flickable` a 620 px: el clic no mostraba nada visible.

Corrección: el bloque de detalles se dibuja **directamente bajo la línea
de estado** (`music-eq.slint`), decide solo el flag de sesión (sin el OR),
la etiqueta refleja el estado («Solución de problemas» ⇄ «Ocultar
detalles») y el detalle termina con una línea de acción recomendada según
el estado (`Acción recomendada: …` en `music_ui.rs::detail`).

Verificado con clics reales en la aplicación: en estado listo («Aplicado;
falta comprobar el efecto.») y en estado sin Device válido
(«No hay un Device válido para la salida elegida.», con el campo manual de
`Device:` visible dentro del bloque). Las capturas de los 13 escenarios
(11 estados + comprobado y restauración) en las 7 combinaciones de tema se
regeneraron con el test de capturas (91 imágenes en
`C:\mfbuild\capturas-estados` durante la verificación).

## BUG 3 — Al reiniciar: «aún no se aplicó» y archivo solo con cabecera

Causa: al arrancar, `attach` solo sincronizaba el Device automático; nadie
re-escribía el archivo gestionado. La aplicación solo corría al pulsar
acciones, en el guardado diferido (150 ms) o al reactivar la ventana. Si el
archivo divergía —un cierre en esa ventana de 150 ms, un crash con
`panic=abort` que salta `flush_on_close`, o un `Preamp` de prueba dejado a
mitad de una comprobación— al volver aparecía «El perfil de música aún no
se aplicó» y había que pulsar «Aplicar». (El texto es solo cabecera cuando
al escribirlo el EQ estaba apagado o el Device no era válido:
`music.rs::text`.)

Corrección:

- En el arranque (`startup_apply` en `attach`): si el interruptor está
  activo, no hay restauración pendiente y Device/Include son válidos y la
  carpeta es escribible, se escribe el archivo gestionado **sin sonar
  ningún tono** y el panel abre ya en «Aplicado; falta comprobar el
  efecto.».
- Al cerrar, el archivo gestionado se mantiene siempre (antes solo si
  había cambios sucios): `perform_shutdown` llama a `flush_on_close` en
  todo caso; apagar el interruptor escribe la cabecera (sin efecto), igual
  que antes.

## Banda de 31 Hz y líneas omitidas

La banda de 31 Hz en «No» es un **ajuste del usuario persistido**, no el
defecto del perfil: en `%APPDATA%\MicForge\config.toml`, bloque `[music]`,
`enabled = [false, true, …]` y `profile = 2` («Música equilibrada», cuyas
ganancias no tocan `enabled`; solo «Restablecer» vuelve a activar las 10).

Desactivar una banda omite su línea: `music::text` solo escribe las bandas
con `enabled[i]`, la prueba
`commands_are_scoped_and_disabled_bands_are_omitted` lo verifica, y el
archivo real actual no tiene línea `Filter 1` (empieza en `Filter 2`).

## Pruebas

### Regresión que fallaba antes

`comprobar_y_cada_callback_sobreviven_a_la_reentrada` (`src/ui/mod.rs`):
parsea los `callback` del componente raíz `Studio` de `app.slint` (uno
nuevo sin brazo aquí hace fallar el test), invoca la acción 10
(«Comprobar») y el resto de acciones seguras del panel, alterna
«Solución de problemas» dos veces e invoca cada callback de la aplicación.

Sobre el código anterior falló con el panic de producción:

```text
thread 'ui::tests::comprobar_y_cada_callback_sobreviven_a_la_reentrada' panicked at src\ui\music_ui.rs:459:25:
RefCell already mutably borrowed
test result: FAILED. 0 passed; 1 failed
```

Sobre el código corregido pasa. Cuatro callbacks no se invocan a propósito
(y el test afirma que la lista de exceptuados es exactamente esa:
`open-sound`, `open-guide`, `reboot-now`, `uninstall-cable`, porque abren
paneles del sistema, el navegador o un `MessageBox` bloqueante sin
atención). Las acciones de música 13/19/20/21 (navegador, portapapeles +
Explorer, Device Selector, carpeta) tampoco se invocan en el test.

### Unitarias nuevas

- `resultado_del_hijo_se_aplica_y_restaura_en_toda_salida`: éxito, no
  visible, cancelación y fallo restauran el archivo real y limpian
  `pending_restore` en los cuatro casos.
- `salida_del_hijo_se_parsea_y_el_crash_es_fallo`: parseo de
  `applied`/`notvisible`/`CANCELLED`/`ERR` y salida vacía o sin resultado
  (crash del hijo) como `Failed`.

### Clics reales (release, `SendInput`)

10 clics consecutivos en «Comprobar» con el motor en marcha (perfil real) y
10 con el motor detenido (perfil temporal con `auto_start_audio = false`),
esperando al proceso hijo en cada uno: **20/20** lanzaron el hijo
(~7,5 s), la aplicación siguió viva, el archivo APO quedó restaurado con
el `Preamp` real (-2,5 dB) y `crash.log` no apareció (el anterior se
conservó como `C:\mfbuild\crash-2026-12-12-2227.log`). La medición real
informó «Comprobado automáticamente: 15,2 dB de atenuación con Preamp
-15 dB».

### Suite completa

- `cargo fmt --check`: limpio.
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `cargo test`: **103 + 2 + 1 superados**, 1 ignorado (benchmark DSP).

## Binarios (`dist\`, desde copia limpia sin espacios)

| Archivo | Bytes | SHA-256 |
|---|---:|---|
| `MicForge.exe` | 10.611.200 | `C7A519D6D23316DC62F485ABB3E6092D0BC0EE774EE716C494C8591A8517EEFB` |
| `MicForge-portable.zip` | 3.924.071 | `C14E4EB935E61CA4EBD42A4D61005ACD2D7D2E2CBC8211E848A8E089C9507597` |

Compilación en `C:\mfbuild\limpieza` (ruta sin espacios, toolchain GNU;
en la ruta del proyecto `windres` no acepta los espacios).

## Cambios por archivo

- `src/ui/music_ui.rs`: reescritura del manejador (cola+drenaje+snapshot),
  comprobación en proceso hijo con vigilante y timeout, arranque con
  aplicación automática, detalle con acción recomendada, cancelación al
  cerrar, tests nuevos.
- `src/ui/mod.rs`: macro de callbacks con reintentos acotados y log;
  `apply_pending` sin préstamo al pintar presets; apagado con cancelación
  y guardado siempre; test de regresión.
- `src/ui/preset_ui.rs`: `presets_view()` + `render_presets()`.
- `src/ui/native.rs`: `Weak` clonado fuera del préstamo en `window_proc`.
- `src/ui/music-eq.slint`: bloque de detalles bajo la línea de estado.
- `src/music.rs`: `device_guid` a `pub(crate)` y `device_name_for_guid`
  para el modo hijo.
- `src/main.rs`: modo hijo `--music-check <device-guid> <device>` (antes de
  la instancia única), resultado por stdout.

## No validado

- Los cuatro callbacks exceptuados y las acciones de música que abren
  aplicaciones externas (arriba): no invocados en el test headless ni con
  clics, para no abrir navegador/Explorer/MessageBox en la máquina.
- El timeout de 15 s y el crash del hijo no se indujeron en vivo (solo
  parseo y restauración unitarios); matar al padre a mitad de una
  comprobación y recuperar al arrancar tampoco se ejercitó en vivo.
- Clics reales solo con el tema del usuario (Cyberpunk/Night City); las
  otras 6 combinaciones se verificaron por render headless, no con ratón.
- El toggle de «Solución de problemas» con clics reales en dos estados
  (listo y sin Device); el resto de estados comparte el mismo camino y se
  apoya en las capturas 13×7 y en el test de regresión.
- ASIO, modo exclusivo y salidas distintas de la del usuario: sin cambios
  de comportamiento, no probados aquí.
- El instalador (`tools/crear-instalador.ps1`, ISCC) no se regeneró.
