# Informe de usabilidad

Cambios aplicados sobre MicForge (Rust + Slint, renderer software) en seis fases.
No se rediseñaron pantallas ni se alteraron las paletas Aura, Cyberpunk o Gamer.
No se tocó DSP, RNNoise, EQ de micrófono ni el formato de presets.

## 1. Legibilidad y contraste

- `Theme.on-accent` y `Theme.on-accent-disabled` se calculan con la luminancia
  WCAG del acento y se aplican al texto de los botones sólidos. Las paletas
  existentes no cambiaron de valor.
- Etiquetas de botón: 12 px lógicos como mínimo y peso 600 (semibold) en
  `StudioButton` compacto; el resto sigue en 13 px.
- El test `button_text_meets_wcag_contrast_in_every_combo_and_state` recorre los
  7 combos × 5 estados (normal, hover, pulsado, foco, deshabilitado) y exige
  ≥ 4,5:1, o ≥ 3:1 cuando el botón está deshabilitado.
- El "Volver" rosa de Night City venía de `colorize: Theme.danger` en el botón
  borde-sólido; ahora usa el acento del tema. Edgerunners conserva su magenta
  porque su acento es magenta.
- Capturas A/B de Avanzado y del ecualizador de música en los 7 combos; los
  tests headless `captures_advanced_music_in_seven_variants` y
  `captures_eq_section_with_music_preset` generan los PPM.

## 2. Emparejado render ↔ captura y estado único

- `audio::Devices` separa las capturas virtuales (`CABLE Output`, `CABLE Out
  16ch`, variantes A/B y Hi-Fi) de los micrófonos físicos.
- `Devices::capture_for` empareja por nombre normalizado; cada render solo es
  elegible si su captura está activa. `preferred_cable` prefiere `CABLE Input`
  sobre `CABLE In 16ch`.
- Al arrancar, una salida guardada sin par se migra a la mejor pareja, se avisa
  en la barra de estado y se registra en el log. El caso real detectado
  (`CABLE In 16ch` sin `CABLE Out 16ch`) ya no se ofrece.
- El selector marca `(sin par de grabación)` y no ofrece esas salidas salvo que
  se active "Mostrar todas las salidas"; al elegirlas se avisa y se registra
  que Discord/OBS no recibirán audio.
- La barra de estado única muestra Todo listo / Atención / Error con una sola
  acción: `Reparar` si hay problema, `Probar` si todo está listo.
- `Probar` ejecuta una prueba real de 2 s (≤ 3 s) capturando el par y
  comparando con el nivel de entrada; no sondea de forma continua.
- `Reparar` reenumera, reelege micrófono y salida, reinicia el motor si estaba
  activo, repite la prueba y enumera en el estado qué cambió. Solo pide
  elevación si falta el driver (flujo existente del instalador).
- En Discord/OBS se muestra siempre `En Discord/OBS elige: <captura pareada>`.
- La barra de estado se tiñe al 8 % (`estado.mix(Theme.panel, 0.08)`): el texto
  claro queda a ~12:1 sobre el fondo. La primera versión usaba el orden de
  argumentos al revés y pintaba 92 % de acento; se detectó en la captura real.

## 3. Inicio con Windows y bandeja

- `--autostart` arranca minimizado en la bandeja; `--minimized` sigue siendo
  válido. El registro `HKCU\...\Run` no requiere elevación.
- Valores por defecto: `auto_start_audio = true`, `auto_reconnect = true`. El
  micrófono predeterminado se sigue mientras no haya una selección explícita.
- La casilla "Iniciar MicForge con Windows, minimizado en la bandeja" está
  visible en Configuración. El asistente de instalación existente la incluye en
  su pantalla final, pero ese asistente no se abre desde la interfaz actual; se
  deja anotado como deuda, no como validado.
- Menú de bandeja: Abrir, Iniciar/Detener procesamiento, Silenciar/Activar,
  Preset (submenú con EQ y Micrófono), Reparar y Salir. `Ctrl+Mayús+M` sigue
  silenciando con la ventana minimizada. Instancia única sin cambios.

## 4. Línea `Device:` de Equalizer APO

- Se retiró el campo "Pega Device…" de la fila principal del ecualizador de
  música; ahora vive dentro de "Solución de problemas".
- Si "Seguir el dispositivo predeterminado" está activo (por defecto), MicForge
  toma la salida predeterminada de Windows y genera `Device: <id de endpoint>`.
  El id se valida contra `MMDevices\Audio\Render` antes de darlo por bueno.
- Sin `Device:` válido no se escriben filtros: el archivo queda solo con la
  cabecera y el estado lo indica.
- Verificación: se mantiene la prueba existente de 3 s con atenuación y la
  pregunta "¿Bajó el volumen?" porque no se añadió la medición automática con
  tono de 1 kHz y loopback. WASAPI sí permite capturar un endpoint de
  reproducción con `AUDCLNT_STREAMFLAGS_LOOPBACK`; lo que no está verificado en
  este equipo es que esa captura refleje el efecto de Equalizer APO (depende de
  que el APO del endpoint se procese antes del punto de captura). Queda como
  mejora futura, no como imposibilidad de la API.

## 5. Instalador

- `installer\MicForge.iss` instala en `%LOCALAPPDATA%\Programs\MicForge` sin
  administrador, crea accesos en Inicio y (opcional) escritorio, ofrece la tarea
  de autostart con `--autostart` y no incluye VB-CABLE ni Equalizer APO.
- El desinstalador pregunta antes de borrar `%APPDATA%\MicForge`; por defecto
  conserva configuración y presets.
- `tools\crear-instalador.ps1` usa Inno Setup 6 si está instalado; si no, genera
  `dist\MicForge-portable.zip`. Documentación de SmartScreen y firma en
  `docs\instalador.md`.

## 6. Rendimiento

Medido sobre el release de esta tanda, ventana 1200×775 físicos (125 %),
`APPDATA` aislado, motor con `Microphone Array` → `CABLE Input`, diez cambios de
tema/ajuste por tanda. CPU es el uso del proceso completo en la ventana de
medición, no de un hilo.

| Escenario | WS | Private | CPU |
|---|---|---|---|
| Reposo, motor detenido | 24,58 MiB | 9,32 MiB | 0,00 % |
| Motor procesando | 26,31 MiB | 10,00 MiB | 20,20 % |
| Avanzado abierto | 25,11 MiB | 9,54 MiB | 0,00 % |
| Tras 10 cambios | 27,06 MiB | 10,99 MiB | 0,22 % |

En reposo el proceso no consume CPU apreciable ni sondea audio; con el motor
activo usa ~0,2 de un núcleo lógico (equipo de 8), que es el coste de RNNoise
y del EQ. El salto de "10 cambios" es la caché de glifos y superficies de los
tres temas en su primer recorrido (~2–5 MiB según la tanda); no crece con los
cambios siguientes ni con el tiempo, y desaparece al no volver a rasterizar.

- "WS 59,52 · Private 29,21 MiB": WS es el conjunto de trabajo residente, que
  incluye DLLs compartidas, fuentes y cachés de imágenes; Private es memoria
  privada confirmada (montón, pilas y búferes). La diferencia (~30 MiB) son
  páginas compartidas o de solo lectura. Private es la cifra que crece con el
  uso; WS depende de qué DLLs estén residentes.
- Latencia mostrada (ejemplo 81 ms): 20 ms fijos + 6 ms de gate
  (`2 × ataque`, acotado 2–12) + 3 ms de lookahead + colchón adaptativo + lo
  medido de WASAPI. Con colchón de 35 ms: 20 + 6 + 3 + 35 + ~17 = 81 ms. El
  colchón es el término que más crece y el que se ajusta solo.
- Compresor: liberación con rango 5–2000 ms y valor por defecto 120 ms
  (`config::Dsp::default`), confirmado en la interfaz de Avanzado.

## 7. Validación

- `cargo fmt --all -- --check` limpio.
- `cargo check --all-targets` sin avisos y `cargo clippy --all-targets -D
  warnings` sin avisos.
- `cargo test` completo: 88 pruebas de librería y 3 de integración, 0 fallos
  (una ignorada, la de rendimiento manual).
- Capturas headless del ecualizador de música y de Avanzado en los 7 combos,
  más los estados de botón, el selector de salidas y los avisos de cable, en
  `Capturas\usabilidad`.
- Arranque real del release con `APPDATA` aislado para la medición de RAM/CPU y
  captura de la ventana; no se abrió `CABLE Output` ni se guardó audio.
- `dist\MicForge.exe`: 10.724.352 B, SHA-256
  `74E94B962D3AF92FE5941FC94B2E159B93A9F894B0E9FD74183062754E49A87D`.

## 8. No validado

- Discord y OBS reales recibiendo el audio.
- Bandeja, atajo global y autostart en una sesión de escritorio real.
- Equalizer APO después de una actualización de Windows.
- Instalador en una máquina virtual limpia y firma/SmartScreen.
- Medición automática de la salida de música por loopback (no implementada).

## 9. Commits sugeridos

```
usabilidad(fase 1): contraste WCAG y etiquetas de botón de 12 px
usabilidad(fase 2): emparejar render y captura, estado único, probar y reparar
usabilidad(fase 3): autostart con --autostart y menú de bandeja completo
usabilidad(fase 4): generar y validar la línea Device de Equalizer APO
usabilidad(fase 5): instalador sin administrador y ZIP portable
usabilidad(fase 6): mediciones de RAM, CPU y latencia
```
