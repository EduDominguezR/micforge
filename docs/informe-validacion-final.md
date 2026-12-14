# Validación final del arreglo del EQ de música

Fecha: 13/12/2026. Sin features nuevas salvo lo pedido en el punto 4
(retiro completo del EQ al «Restaurar» y oferta en el desinstalador). No se
tocó el camino del micrófono ni el DSP.

## 1. Hijo que falla: cuelgue, crash y basura

Se sustituyó en disco el ejecutable de una copia de validación por un falso
controlado por entorno (`FAKE_MODE`) y se pulsó «Comprobar» con clics
reales (`SendInput`). El padre (el real, en memoria) siguió vivo en los
tres casos, mostró el fallo y restauró `micforge_music.txt` (contenido real
con `Preamp: -2.5 dB` y filtros), con `pending_restore = false` en la
configuración y sin `crash.log`:

| Caso | Simulación | Mensaje en pantalla | Restaurado |
|---|---|---|---|
| (a) Cuelgue | El falso duerme 60 s sin escribir nada | `La comprobación falló: tiempo agotado (15 s)` | Sí |
| (b) Crash | El falso sale con código 3 sin protocolo | `La comprobación falló: el proceso de medición terminó sin resultado` | Sí |
| (c) Basura | El falso imprime líneas sin protocolo y sale 0 | `La comprobación falló: el proceso de medición no devolvió resultado` | Sí |

En el caso (a) se hizo además una corrida instrumentada: el PID del hijo
(`--music-check {32aca51c-…}`) apareció a los 0,4 s y ya no existía a los
17,3 s (muerto por el vigilante a los 15 s). En las corridas por script, el
sondeo por WMI del propio script conservó una entrada de proceso hasta su
tope de espera, pero la lista final quedó sin ningún `MicForge.exe`
residual: no quedan huérfanos.

**Bypass de instancia única, bandeja y autostart:** la rama
`--music-check` en `src/main.rs` va antes de `Instance::acquire` y de
`ui::run` (que crea la bandeja vía `Desktop::new` y sincroniza el
autostart), y devuelve sin crear ventana. Evidencia: en las 140
comprobaciones de la sección 2 el hijo siempre corrió en paralelo al padre
(si la instancia única le aplicara, habría salido al instante sin medir); y
en CLI, `--music-check no-es-guid` con stdin cerrado responde
`MUSIC_CHECK_ERR No hay una línea Device válida`, sale 0 en 0,07 s y no
deja procesos.

## 2. Estrés de clics reales en los 7 temas

`SendInput` sobre «Comprobar» (esperando al hijo) y «Solución de
problemas» (10 alternancias), en las 7 combinaciones de tema/variante
(Pizarra, Cálido, Night City, Edgerunners, RGB, Matrix, Sangre) y con el
motor en marcha y detenido: **140/140 comprobaciones lanzaron el hijo y
terminaron vivas, sin `crash.log`** en ningún perfil. El toggle se verificó
visualmente en Night City (detalles visibles tras el 1.er clic) y en Matrix
(ocultos tras el 10.º). Las primeras corridas sirvieron para corregir el
arnés de medida (detección del hijo por línea de comando y verificación
por píxeles de la apertura del panel); los resultados de arriba son de las
corridas corregidas.

## 3. Callbacks que abren cosas externas

Se ejercitaron sin panic (test `callbacks_externos_no_panican`, marcado
`#[ignore]` porque abre aplicaciones en el escritorio; se ejecutó a mano):

- `Abrir Sonido` (`open-sound` → `mmsys.cpl`), incluido con el estado
  prestado en ese momento (reentrada: queda diferido y se aplica al
  soltar, sin panic).
- Acciones de música 13 (página oficial), 21 (abrir carpeta), 20 (Device
  Selector) y 19 (handoff: copiar al portapapeles + abrir carpeta).
- `open-guide` y `uninstall-cable` (página oficial, rama sin instalación
  automática) y `copy-cable-report` (portapapeles).

Los procesos nuevos abiertos durante la prueba (Edge) se cerraron por PID.
Casos «no disponible» verificados sin efectos colaterales en la suite
normal: `open_selector` sobre una carpeta vacía devuelve falso y
`open` sobre una ruta inexistente devuelve falso, ambos sin panic.
Queda a mano del usuario que en su escritorio se observan las ventanas
esperadas (en esta sesión de agente no hay escritorio interactivo visible;
la verificación fue por proceso y por ausencia de panic, no visual).

## 4. Cierre, interruptor apagado, «Restaurar» y desinstalación

| Situación | `micforge_music.txt` | Línea `Include:` |
|---|---|---|
| MicForge se cierra (EQ activo) | Se mantiene con el texto real (Device, Preamp, filtros) | Permanece |
| MicForge se cierra (EQ apagado con el interruptor) | Solo la cabecera (sin efecto) | Permanece |
| «Restaurar» (acción 11 tras una comprobación interrumpida) | **Se borra** | **Se retira**, con copia previa |
| Desinstalar con la oferta aceptada | **Se borra** | **Se retira**, con copia previa |
| Desinstalar sin aceptar la oferta | Queda como esté (cabecera o texto real) | Permanece (inofensiva si el archivo es solo cabecera) |

Cambios realizados para cumplir el punto:

- `music::remove_managed(dir)` (nuevo): copia `config.txt` a
  `config.txt.micforge.bak` (o `…-restaurar.bak` si ya existe), retira
  solo la línea `Include` de MicForge conservando el resto de líneas,
  el BOM y el tipo de salto de línea, y borra el gestionado **solo si es
  nuestro** (si el archivo es ajeno, error y no se toca nada). Idempotente.
  Prueba unitaria `remove_managed_quita_el_include_con_copia_y_es_idempotente`.
- La acción «Restaurar» ahora usa `remove_managed`, limpia
  `pending_restore` y lo guarda, dejando un mensaje claro. Ojo: la
  **recuperación automática al arrancar** (`music::restore`, tras un crash
  a mitad de comprobación) no cambia: conserva el EQ y reescribe el
  archivo real. «Restaurar» manual es la retirada completa pedida aquí.
- `tools/quitar-eq-musica.ps1` (nuevo): misma lógica para uso manual o
  desde el desinstalador; descubren la carpeta de Equalizer APO por
  registro o `%ProgramFiles%`. Probado en una carpeta temporal (retira el
  Include, conserva el resto, crea la copia y borra el gestionado;
  segunda pasada idempotente).
- `installer/MicForge.iss`: en `usUninstall` pregunta «¿Quitar también el
  EQ de música de la configuración de Equalizer APO?» (con copia) y, si se
  acepta, ejecuta el script anterior; si falla, avisa. La oferta existente
  de borrar la configuración de MicForge se mantiene intacta.

## 5. Suite y binarios

- `cargo fmt --check`: limpio.
- `cargo clippy --all-targets -- -D warnings`: limpio.
- `cargo test`: **105 + 2 + 1 superados**, 0 fallos, 2 ignorados (benchmark
  DSP y el test manual de callbacks externos).

Binarios desde la copia limpia `C:\mfbuild\limpieza` (sin espacios), el
mismo ejecutable ejercitado en las secciones 1–2:

| Archivo | Bytes | SHA-256 |
|---|---:|---|
| `dist\MicForge.exe` | 10.613.760 | `16ABA489EC00EA1E10109C6E4AE6B3064210A52BFD28136780CA548BF4A7C8D5` |
| `dist\MicForge-portable.zip` | 3.925.364 | `2268906D1FEFC39157618BD231A54C419F48D5AB27DA41069332D5BD5D1FD18F` |

## No validado

- El `.iss` no se compiló (ISCC no está instalado): la lógica de
  desinstalación quedó probada por la vía del script PowerShell y del
  código Rust equivalentes, no por el instalador compilado.
- Las ventanas externas del punto 3 no se vieron (sesión sin escritorio
  visible); se verificó apertura por proceso y ausencia de panic.
- `mmsys.cpl`, Device Selector, Explorer y navegador se ejecutan de verdad
  en esta máquina; en otra sin Equalizer APO instalado, el selector
  devuelve falso con mensaje (cubierto por la prueba de carpeta vacía).
- El timeout de 15 s con un hijo real colgado de verdad (WASAPI bloqueado)
  no se indujo: se simuló con el falso de la sección 1. Matar el proceso
  padre a mitad de comprobación y recuperarse al arrancar tampoco se
  ejercitó en vivo (la ruta está cubierta por `music::recover` y su prueba
  existente).
- ASIO/modo exclusivo y salidas distintas de la del usuario, sin cambios:
  no probados aquí.
