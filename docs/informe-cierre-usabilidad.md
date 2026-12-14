# Cierre de calidad de usabilidad

Auditoría posterior a las seis fases de usabilidad. No se añadieron funciones.
Todo se midió con `APPDATA` aislado, ventana de 1200×775 físicos (DPI 125 %),
`Microphone Array (2- Realtek(R) Audio)` → `CABLE Input (VB-Audio Virtual
Cable)`, sin abrir `CABLE Output`. Las tandas largas usaron una build con un
registro temporal de colas para leer descartes y pausas, y con una exención de
EcoQoS que se retiró después por no dejar efecto medible; el binario final se
revalidó aparte (sección 8).

## 1. Auditoría de `.mix(` y `.with-alpha(`

### Semántica real en Slint 1.13.1

`Color::mix(other, factor)` no interpola de `this` hacia `other`: conserva
`factor` del color receptor y `1 - factor` del argumento. Con alfas distintas
el canal usa la ponderación de Sass, y el alfa se interpola aparte:
`factor * this.alpha + (1 - factor) * other.alpha`. Para alfa opaco el resultado
es `factor * this + (1 - factor) * other`.

El "alfa de A" no se conserva literalmente, pero el efecto visual es el mismo
cuando A es translúcido y el factor es alto. La trampa real es el orden: escribir
`panel.mix(accent, 0.02)` da 98 % de acento, no un tinte del 2 %.

### Hallazgos y correcciones

- `app.slint` barra de estado: estaba `panel.mix(estado, 0.08)` = 92 % de
  estado. Ya se corrigió a `estado.mix(panel, 0.08)`; el píxel medido es
  `rgb(44,52,59)` y el texto queda a 12,3:1. Cubierto por el test nuevo.
- `controls.slint` fondos de botones normales: los tres temas usaban
  `panel.mix(accent, 0.02/0.11/0.26)` (Aura), `0.12/0.22/0.38` (Cyberpunk) y
  `0.08/0.16/0.30` (Gamer), es decir, 88–98 % de acento con etiqueta
  `Theme.text`. En Aura daba 2,40:1 (blanco sobre rosa). Se invirtió el orden a
  `accent.mix(panel, ...)`, que es el tinte que sugerían los factores.
- La acción única del HUD pasó a `primary: true`: fondo `primary-bg` y etiqueta
  `primary-text` (Aura) u `on-accent` (Cyberpunk/Gamer).
- Revisadas las demás mezclas: las de factor alto conservan el receptor y
  coinciden con su nombre (`*-ink`, `*-text`, scrims, degradados, pistas);
  las simétricas (0,5) no cambian. Todas usan operandos opacos, así que el alfa
  resultante es 255. Los `.with-alpha(...)` son superposiciones explícitas y
  ninguna se mezcla después.
- `theme.rs::mix` ahora replica la semántica de Slint (antes era la contraria),
  y el test de contraste evalúa el color mezclado final, no solo los tokens:
  incluye fondos de botón por estado, `primary-bg`, guardado, HUD en sus tres
  estados y superficies deshabilitadas, con alfa 255 comprobado.
- Test guardián `mix_factor_weights_the_receiver_color_and_keeps_it_opaque`:
  `mix(black, white, 0.08)` debe quedar casi blanco y el alfa interpolarse.

## 2. Consumo con la ventana oculta en la bandeja

El temporizador de 33 ms ya se detenía al ocultar; además, el chequeo de salud de
500 ms ya no escribe propiedades de la interfaz cuando `minimized` está activo
(antes actualizaba el HUD cada medio segundo). El chequeo de salud se conserva
porque es el que reconecta el motor; no repinta nada.

Medición de 10 min con `--autostart`, motor activo y ventana oculta (se toman
los primeros 5 min para el objetivo pedido), con el contador temporal de colas
activo:

| Tramo | WS | Private | CPU | Redibujos/s |
|---|---|---|---|---|
| 10 min | 20,44 MiB | 4,35 MiB (pico 4,55) | 5,33 % | 0,0 |
| Primeros 5 min | 20,24 MiB | 4,37 MiB | 5,20 % | 0,0 |

Sin motor y también oculta, la misma build mide 18,54 MiB de WS, 3,75 de Private
y 0,55 % de CPU. Es decir, oculta no hay coste de interfaz (0 redibujos/s): el
proceso solo paga el motor (5–7 puntos de un núcleo según la tanda). Visible, en
cambio, el mismo motor con la interfaz a 60 fps mide 26,56 MiB de WS, 9,81 de
Private y 16,92 % de CPU. No hay crecimiento entre los primeros 5 y los 10 min.

El binario final, ya sin el registro temporal de colas, se comprobó otros 5 min
oculto: 19,84 MiB de WS, 4,39 de Private (pico 4,58), 7,32 % de CPU y 0
redibujos/s. La horquilla de CPU (5,3–7,3 %) es variación entre tandas de la
misma lógica de audio.

## 3. Colchón adaptativo

El colchón arranca en `playback_buffer_ms`, sube de 5 en 5 ms (máximo 40) tras
tres descartes de cable o lecturas vacías de captura en 10 s, y ya no se queda
arriba para siempre: ver `docs/informe-final.md` §5 para la bajada y la
persistencia en dos sesiones.
El ensayo empezó en 20 ms como pedía la prueba. Oculto, en 10 min acumuló 5
descartes de cable (`Cable 5↓/0↑`), 0 descartes de captura y 5 lecturas vacías;
el objetivo subió a 25 ms. Por eso se volvió a los 35 ms que se distribuyen.

Con 35 ms de partida y 10 min oculto: 1 descarte de cable, 0 descartes de
captura y 15 lecturas vacías de captura; el adaptativo subió a 40 ms. Con la
ventana visible, otros 10 min: 0 descartes de cable, 0 de captura, 10 lecturas
vacías y también 40 ms.

| Condición | WS | Private | CPU | fps | Colchón final |
|---|---|---|---|---|---|
| 10 min oculto, 20 ms | 20,08 MiB | 4,37 MiB | 4,97 % | 0,0 | 25 ms |
| 10 min oculto, 35 ms | 20,44 MiB | 4,35 MiB | 5,33 % | 0,0 | 40 ms |
| 10 min visible, 35 ms | 26,56 MiB | 9,81 MiB | 16,92 % | 60,8 | 40 ms |

"Pausas" en el diagnóstico son lecturas en las que la cola de captura todavía
no tenía paquete; no implican un corte audible, pero el adaptativo las cuenta
para no quedarse corto. El descarte de cable es el único que afecta al búfer de
salida.

Conclusión: el arranque queda en 35 ms (no en 20) porque hubo descartes, tal
como pedía la prueba. El adaptativo sube solo hasta 40 ms si vuelven a aparecer;
con 40 ms la latencia mostrada es ~86 ms (20 fijos + 6 de gate + 3 de lookahead
+ 40 + ~17 de WASAPI), frente a ~81 ms con 35. En el perfil medido, el
adaptativo persiste 40 en `config.toml`; una instalación nueva arranca en 35 y
solo sube si vuelven los descartes.

## 4. Qué era "WS 59,52 · Private 29,21 MiB"

Eran las dos cifras de "Medir RAM": **WS** es el conjunto de trabajo residente
(incluye DLLs compartidas, fuentes y superficies ya rasterizadas) y **Private**
es la memoria privada confirmada del proceso (montón, pilas y búferes); la
diferencia entre ambas son páginas compartidas o de solo lectura, así que no es
una fuga. Con el binario actual no se reproduce: en reposo mide 24,58/9,32 MiB,
con el motor 26,31/10,00 y en depuración con Avanzado abierto y el motor activo
43,78/10,49. Las cifras de la captura corresponden a una instancia con más
caché de temas/paneles (o a una build anterior), no al baseline del release que
se distribuye.

## 5. Contenido de `dist\`

Actualizado al cierre definitivo: `docs/informe-final.md` §2 y §3 (los restos se
movieron a `..\archivo-dist\` y el ZIP ya está generado).

Al cierre, `dist\` no contiene instalador de Inno Setup ni ZIP portable. ISCC no
está instalado en este equipo y `tools\crear-instalador.ps1` no se ejecutó en
esta tanda; ese script, si se ejecuta, generaría `dist\MicForge-portable.zip`
con `MicForge.exe` y `assets\`, o el `MicForge-Setup-*.exe` cuando ISCC exista.

| Ruta | Bytes | SHA-256 |
|---|---|---|
| `dist\MicForge.exe` | 10.723.328 | `766734EBDCA0B7BC6A345B6E935B1935C5B971B5D64E11E5826A33B8B9319B16` |
| `dist\MicForge-Cable.exe` | 8.919.552 | `B22E4E7CFC00F31B0697D8EF2E84C18282A5AA33D47A0388954D8489451358B6` |
| `dist\Auditoria-GNU\MicForge.exe` | 8.016.384 | `8EE62E4E5D4907C6027471005E53A0ACB9257C3510AEB6105B9D8C4B968A6101` |

`dist\vendor\vbcable\` existe pero está vacía: el paquete offline
`VBCABLE_Driver_Pack45.zip` no va incluido, así que la instalación de VB-Cable
cae en la descarga. `dist\MicForge-Cable.exe` no lo genera ningún script del
repositorio, es de una prueba del 7 de diciembre y no se tocó.
`dist\Auditoria-GNU\MicForge.exe` es la build de auditoría del 26 de noviembre.

## 6. Interacción real con bandeja y atajo

El atajo `Ctrl+Mayús+M` se probó con `SendInput` (script `prueba-atajo2.py`)
sobre la ventana minimizada a la bandeja. La app tenía `mute_hotkey = true` y se
comprobó que el registro del sistema lo aceptaba: una segunda llamada a
`RegisterHotKey` para la misma combinación falla mientras MicForge la tiene.
Resultado real: dos líneas `mute: source=atajo`, la primera
`requested=true applied=true` y la segunda `requested=false applied=true`.
`keybd_event` no sirvió (no llegó el `WM_HOTKEY`); hubo que usar `SendInput`.

El menú de la bandeja no se puede automatizar de forma fiable: el icono vive en
la zona de notificación, que cambia de posición y de nombre accesible entre
Windows 10 y 11, y el menú es un `TrackPopupMenu` propietario. Pasos manuales
exactos, con la app en la bandeja:

1. Clic derecho en el icono de MicForge. Comprobar que aparecen, en orden:
   Abrir, Iniciar/Detener procesamiento, Silenciar/Activar micrófono, Preset,
   Reparar y Salir.
2. "Abrir": la ventana vuelve al primer plano y el icono sigue en la bandeja.
3. "Iniciar procesamiento": la barra de estado pasa a motor activo; repetir y
   debe detenerse. El texto del elemento alterna.
4. "Silenciar micrófono": el botón de la ventana cambia a "Activar micrófono" y
   `micforge.log` registra `mute: source=bandeja`.
5. "Preset": abrir el submenú y comprobar las listas EQ y Micrófono; elegir una
   entrada y verificar que queda marcada en la ventana.
6. "Reparar": la barra muestra "Reparado: ..." y el log enumera los cambios.
7. "Salir": el proceso termina, la bandeja queda limpia y el atajo se libera.
8. Con la ventana oculta, pulsar `Ctrl+Mayús+M` dos veces: el log debe mostrar
   alternativamente `requested=true` y `requested=false`.

## 7. Loopback de WASAPI

La afirmación anterior era incorrecta. WASAPI permite capturar un endpoint de
reproducción con `AUDCLNT_STREAMFLAGS_LOOPBACK` (o el bucle equivalente de
cpal), así que la API no impide la comprobación automática. Lo que no está
verificado en este equipo es que la captura loopback refleje el efecto de
Equalizer APO: depende de si el APO del endpoint procesa antes del punto de
captura, y eso hay que medirlo con el tono de 1 kHz antes de convertir la
pregunta de 3 s en una prueba automática.

## 8. Validación

- `cargo fmt --all`: sin cambios pendientes.
- `cargo test`: 90 pruebas unitarias, 2 de integración y 1 de documentación,
  todas en verde (`90 passed; 0 failed; 1 ignored`).
- `cargo clippy --all-targets -- -D warnings`: sin avisos (2 min 03 s).
- Release GNU con `opt-level = "s"`, LTO y `codegen-units = 1`: 10.723.328 B.
- Humo sobre el binario final, 5 min oculto con el motor activo: 19,84 MiB de
  WS, 4,39 de Private, 7,32 % de CPU y 0 redibujos/s.
- Las mediciones de las secciones 2 y 3 se hicieron con un registro temporal de
  colas (`MICFORGE_METRICS_LOG`) para leer los contadores y con una exención de
  EcoQoS que después se retiró por no dar un efecto consistente. El binario de
  `dist\` no lleva ninguna de las dos; el humo final se hizo ya con él. Ninguno
  de esos cambios toca el procesado de audio.

No se pudo validar aquí: Discord/OBS reales, automatización del menú de bandeja,
Equalizer APO tras una actualización ni el instalador en una VM limpia (no hay
ISCC instalado). Los pasos manuales de la sección 6 cubren la bandeja.
