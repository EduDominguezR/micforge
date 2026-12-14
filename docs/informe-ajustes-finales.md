# Ajustes finales

Correcciones pequeñas de cierre. No se añadieron funciones y no se tocó el camino
del micrófono ni el DSP. Los cambios están en `src/audio/{mod,buffer,probe}.rs`,
`src/music.rs`, `src/ui/{music_ui.rs,music-eq.slint,app.slint,mod.rs}`,
`README.md`, `.gitignore` y `docs/screens/`.

## 1. Tonos de la comprobación de música

- El tono baja de −20 a **−30 dBFS** (amplitud 0,0316) con **50 ms de entrada y
  salida** (un solo tono de 1 s; el resto silencio).
- La medida sigue siendo la amplitud del 1 kHz por loopback; al ser una
  diferencia entre dos capturas del mismo tono, el umbral no cambia. Queda en
  **10 dB** (`MIN_EFFECT_DB`), con la diferencia real medida de 15,5 dB.
  Documentado en `music::verify`.
- La comprobación solo arranca al pulsar **Configurar** (tras confirmar) o
  **Comprobar**. No se ejecuta al arrancar, con `--autostart`, al abrir el panel
  ni al reactivar la ventana.
- Es cancelable: mientras mide, el botón pasa a **Cancelar** y el hilo comprueba
  la bandera entre pasos y dentro de la captura; al cancelar se restaura el
  archivo gestionado y el estado dice «Comprobación cancelada.».
- No bloquea la interfaz: `music::verify` corre en un hilo y la vista se refresca
  con un temporizador de 200 ms.
- Antes de sonar, el estado muestra «Sonarán dos tonos breves por <dispositivo>.»
  y hay 1,5 s de espera de recarga de EAPO antes del primer tono.

## 2. Normalizador de nombres compartido

`audio::normalize_endpoint()` es ahora el único normalizador: minúsculas,
quita el prefijo `N- ` del dispositivo y de la conexión, y quita el sufijo
`(VB-Audio …)`. Lo usan `virtual_endpoint()`/`pair_key()` (detección de cable) y
`music::same_device()`/`default_device()` (Device de música). Tests en
`src/audio/mod.rs`:

- `razer Auriculares (2- Realtek(R) Audio)` == `razer Auriculares (Realtek(R) Audio)`.
- `CABLE Input (VB-Audio Virtual Cable)` → `cable input`.
- `Altavoces (2- Realtek(R) Audio)` → `altavoces (realtek(r) audio)`.

## 3. Device resiliente al cambio de salida

`music_ui::resync()` se ejecuta al reactivar la ventana (`WindowEvent::Focused(true)`)
y al pulsar **Actualizar** (callback `on_refresh_devices`). No hay sondeo.
Si «Seguir el dispositivo predeterminado» está activo, vuelve a resolver el
Device; si el GUID guardado ya no existe, lo regenera para la salida elegida.
Si el archivo gestionado quedó desfasado, lo reescribe. Nunca lanza la
comprobación automática.

Prueba real con `IPolicyConfig::SetDefaultEndpoint` (script de apoyo, no forma
parte de la app), cambiando la salida predeterminada entre
`razer Auriculares (2- Realtek(R) Audio)` y `Altavoces (2- Realtek(R) Audio)` y
reactivando la ventana cada vez (minimizar/restaurar, que dispara `Focused(true)`):

| Salida predeterminada | `device` | `device_command` | `micforge_music.txt` |
|---|---|---|---|
| razer | razer Auriculares (2- Realtek(R) Audio) | `Device: {32aca51c-4f63-4a50-9b73-195882c87407}` | igual |
| Altavoces | Altavoces (2- Realtek(R) Audio) | `Device: {4ec270a4-a714-4316-bb4f-60dea848b38a}` | igual |
| razer (vuelta) | razer Auriculares (2- Realtek(R) Audio) | `Device: {32aca51c-4f63-4a50-9b73-195882c87407}` | igual |

La salida del sistema quedó restaurada en razer (comprobado con `pycaw`).

## 4. Equalizer APO en entradas

Detección: se enumeran los GUID de `MMDevices\Audio\Capture` y se busca cada uno
en `HKLM\SOFTWARE\EqualizerAPO\Child APOs` (el mismo registro que usa el
instalador para las salidas). En este equipo solo existen las dos claves de
salida (`{32aca51c…}` y `{4ec270a4…}`), ninguna de captura, así que el aviso no
se muestra. Cuando exista, el panel muestra en rojo: «Equalizer APO también está
registrado en la entrada «X». micforge_music.txt está limitado con «Device:» a la
salida: el micrófono no debe verse afectado.». El estado simulado está cubierto
en `docs/screens/musica-11-aviso-entrada-aura-pizarra.png` y en las siete
variantes de `Capturas/musica-estados` (regeneradas con el test de capturas).

## 5. Colchón adaptativo

Solo los **descartes de cable** cuentan para subir o aplazar la bajada. Las
lecturas vacías de captura ya no intervienen (`AdaptiveBuffer::observe` recibe
solo `underruns`). Tests: `capture_pauses_do_not_raise_or_postpone` y
`thirty_five_stays_put_without_cable_drops` (con 0 descartes el colchón sigue en
35 ms). El README ya no menciona las pausas como causa de subida.

## 6. Repintado a 30 fps

El bucle visual ya estaba limitado a 30: el temporizador de 33 ms se midió con
marcas de tiempo reales y da **30,0 ticks/s** (huecos de 32–35 ms, mediana 33).
Lo que no coincide es el contador de Slint, que imprime 37–47 «fotogramas» por
segundo porque cuenta presentaciones del backend software, no actualizaciones:
sigue en 47 al desactivar el osciloscopio o los textos, y sin audio marca 0
(nada cambia, nada se pinta). No hay nada del código ensuciando el lienzo entre
ticks.

Medición con la ventana visible, 30 s por versión, `SLINT_DEBUG_PERFORMANCE=refresh_lazy`:

| Versión | fps del contador | CPU | WS / privado |
|---|---|---|---|
| anterior (`micforge-mmcss.exe`) | 45,2 (30–50) | 16,55 % | 32,78 / 10,06 MiB |
| actual, con osciloscopio | 37,0 (6–49) | 14,47 % | 32,51 / 9,78 MiB |
| actual, sin osciloscopio | 47,0 (41–49) | 14,06 % | 26,47 / 9,91 MiB |
| actual, sin textos | 47,0 (45–50) | 18,32 % | 26,42 / 10,05 MiB |

El CPU baja unos 2 puntos frente a la versión anterior y la RAM queda igual; las
diferencias entre brazos caben en el ruido de 30 s. Bajar de 30 presentaciones
exigiría tocar el *frame throttle* de Slint; en la app el tope de 30 se cumple.

## 7. MMCSS y las pausas de captura

El contador `capture_empty` sube cuando el hilo DSP pasa **≥20 ms sin encontrar
paquetes** en la cola de captura (`wasapi.rs`, `gap_since`/`gap_reported`). Con
los 8 núcleos lógicos al 100 % no hay CPU libre: MMCSS eleva la clase del hilo
(base 24) pero no reserva un núcleo. El hilo con más prioridad vacía la cola
antes y luego espera más tiempo, así que es más fácil que se acumulen ventanas
de 20 ms y el contador vea más pausas, aunque no se pierda audio. En los dos
ensayos de 10 min los descartes de cable y de captura fueron **0** y el CPU fue
el mismo (4,73 % vs 4,63 %); la diferencia 76/40 es una sola muestra y no se
repitió en la dirección esperada. Son inofensivas (lecturas vacías, no cortes),
y desde el punto 5 ya no influyen en el colchón. No se cambia nada.


## 8. Capturas y tamaño

`.gitignore` ignora ahora `Capturas/` completa (antes solo `Capturas/*.ppm`), así
que las capturas de trabajo no entran en el repo. Quedan como referencia las seis
del HUD que ya estaban y siete estados de música en `docs/screens` (tema Aura
Pizarra).

Tamaños medidos con `Get-ChildItem -Recurse`: `.git` **5,6 MiB** (712 archivos);
árbol de trabajo sin `.git` **41,6 MiB**, de los cuales 24,3 MiB son `Capturas\`
y 14,0 MiB `dist\`. Sin esas dos carpetas queda en **3,3 MiB**.

## 9. Recompilación de `dist\`

Compilado en `C:\mfbuild\testsrc` (copia sin espacios, toolchain GNU, `-j 1`,
release con LTO) y copiado a `dist\`. El ZIP lo generó
`tools\crear-instalador.ps1` (ISCC no está instalado):

| Archivo | Bytes | SHA-256 |
|---|---|---|
| `dist\MicForge.exe` | 10.568.192 | `89AB5335798E4AB997025D265E4EB529CFD31307E77D8B6D764622D3AEED94CE` |
| `dist\MicForge-portable.zip` | 4.149.642 | `22133960D0E48AC6D565B078CA9F879E7A3B86F9677B9AC653F0A94787958DAE` |

Se extrajo el ZIP en `C:\mfbuild\zip-limpio` (carpeta vacía) con un `APPDATA`
nuevo: el `.exe` arrancó, mostró la ventana, creó `MicForge\config.toml` (1.632 B)
y `micforge.log`, y se cerró sin dejar procesos.

## 10. Sello «Verificado en este equipo»

La cabecera conserva «Ecualizador de música · Experimental» y añade a su lado
«Verificado en este equipo» solo cuando la medición automática de esta sesión
salió bien (`session.verified`). No se guarda en la configuración: al reiniciar
desaparece, y cualquier cambio de banda, perfil, preamp o dispositivo lo quita.
La confirmación manual («Sí» a la pregunta) no pone el sello. Se ve en
`docs/screens/musica-8-comprobado-aura-pizarra.png`.

## 11. Validación

- `cargo fmt --all -- --check`: limpio.
- `cargo clippy --all-targets -- -D warnings`: sin avisos.
- `cargo test --bin micforge`: **100 pasan, 0 fallan, 1 ignorado** (incluye el
  normalizador, el colchón adaptativo, los estados de música y el test de
  capturas, que generó las 91 imágenes PPM).
- `cargo test --test fonts --test windows_icons`: 2 + 1 pasan.
- Device real: razer → Altavoces → razer (punto 3).
- ZIP portable: arranque en carpeta vacía (punto 9).
- Tono: −30 dBFS con fades de 50 ms; umbral 10 dB; la diferencia de loopback
  medida en este equipo es 15,5 dB.

No validado aquí:

- Instalación limpia sin Equalizer APO y permiso denegado real.
- Device Selector con UAC y ASIO/modo exclusivo.
- Discord/OBS reales y bandeja automatizada.
- Instalación en VM limpia (ISCC no está instalado).
- Clics reales sobre el lienzo Slint: las capturas se generan con el renderer
  headless del test, no con el ratón; la pulsación de **Comprobar**/**Configurar**
  no se automatizó.
- Equalizer APO registrado en una entrada real (en este equipo no existe; el
  aviso se cubrió con el estado simulado).
