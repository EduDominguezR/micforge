# EQ de música: diagnóstico y configuración automática

Cierre del panel «Ecualizador de música». No se tocó el camino del micrófono ni
el DSP: los cambios están en `src/music.rs`, `src/ui/music_ui.rs`,
`src/ui/music-eq.slint` y un módulo nuevo `src/audio/probe.rs` que solo se usa
para medir el EQ de música.

## 1. Estado interno real de este equipo

Detectado con una prueba local temporal (ya retirada del código); se puede
repetir abriendo «Solución de problemas», que imprime estos mismos datos.

| Dato | Valor |
|---|---|
| Equalizer APO | 1.4.2, `C:\Program Files\EqualizerAPO` |
| Detección | `HKLM\SOFTWARE\EqualizerAPO` → `ConfigPath = C:\Program Files\EqualizerAPO\config` (existe y tiene `config.txt`) |
| Carpeta de configuración | `C:\Program Files\EqualizerAPO\config` |
| Escritura sin administrador | Permitida (`BUILTIN\Usuarios` tiene control total; la prueba crea y borra `.micforge-<pid>.tmp`) |
| `Include: micforge_music.txt` | Presente, última línea de `config.txt` |
| Copia previa | `config.txt.micforge.bak`, 158 B, sin el Include |
| Device generado | No |
| `micforge_music.txt` | 58 B, solo la cabecera |
| Salida elegida en la app | `razer Auriculares (2- Realtek(R) Audio)` |
| EAPO registrado en | `{32aca51c-4f63-4a50-9b73-195882c87407}` (razer) y `{4ec270a4-a714-4316-bb4f-60dea848b38a}` (Altavoces) |
| Estado calculado | `installed=true writable=true included=true broken=false device_ok=true hooked=true managed=false` → **Aplicar** |

`config.txt` (189 B):

```
Preamp: -15 dB
Include: example.txt
GraphicEQ: 25 0; 40 0; 63 0; 100 0; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 0; 10000 0; 16000 0
Include: micforge_music.txt
```

`micforge_music.txt` (58 B):

```
# MicForge Music EQ (gestionado por MicForge; no editar)
```

### Por qué no se generó el Device

La app tenía `device_command = ""` con `follow_default = true`, así que
`sync_default()` llamaba a `default_device()` y este devolvía `None`. El fallo
estaba en la comprobación del nombre: el registro de MMDevices guarda
`DeviceDesc = razer Auriculares` y `InterfaceFriendlyName = Realtek(R) Audio`,
pero el nombre que muestra Windows (y usa la lista de la app) es
`razer Auriculares (2- Realtek(R) Audio)`. El prefijo `2- ` lo añade la interfaz
para distinguir dos endpoints que comparten nombre de conexión; no está en el
registro. El código antiguo construía `razer Auriculares (Realtek(R) Audio)` y
comparaba con el nombre visible: nunca coincidía.

Segundo fallo latente: `config_dir()` exigía `Configurator.exe`, que la 1.4.2
ya no instala (trae `DeviceSelector.exe` y `Editor.exe`). Aquí no se notó porque
el valor `ConfigPath` del registro existe, pero en una instalación sin ese valor
la app habría dicho «no está instalado».

Además, la salida predeterminada de Windows cambió durante las pruebas de la
razer a los Altavoces; con «Seguir el dispositivo predeterminado» activo la app
cambia con ella, como debe. Para fijar la razer basta desmarcar esa casilla y
elegirla en la lista: el Device se resuelve solo.

## 2. Mensajes por estado y una sola acción

| Estado | Mensaje | Acción |
|---|---|---|
| Sin EAPO | «Equalizer APO no está instalado.» | Página oficial de Equalizer APO |
| Sin permiso | «La carpeta de Equalizer APO no permite escribir sin administrador.» | Copiar Device y abrir carpeta |
| Sin Include | «Falta la línea Include de MicForge en config.txt.» | Configurar |
| Include fuera del final | «El Include de MicForge no está al final de config.txt.» | Abrir carpeta |
| Sin Device | «No hay un Device válido para la salida elegida.» | Configurar |
| No registrado | «Equalizer APO no está registrado en esta salida.» | Abrir Device Selector |
| Sin aplicar | «El perfil de música aún no se aplicó.» | Aplicar |
| Configurado | «Configurado; falta comprobar el efecto.» | Comprobar |
| Comprobado | «Comprobado: Equalizer APO procesa esta salida. Atenuación medida: 15.4 dB.» | Comprobar |
| Pregunta | «La captura loopback no vio el efecto (0,4 dB).» | Sí / No |
| Restauración pendiente | «Restauración pendiente» | Restaurar |

Ningún mensaje dice «Abre Solución de problemas»: el panel de detalles se abre
solo cuando hay un problema y, cuando está abierto, el botón dice «Ocultar
detalles». El detalle muestra carpeta, escritura, Include, Device, archivo
gestionado, salida y registro de EAPO.

## 3. Línea `Device` automática

Sintaxis de la referencia oficial de Equalizer APO 1.4.2:

> **Device:** `<Device pattern 1>; <Device pattern 2>; ...`
> Matches the given pattern to the connection name, device name and GUID of the
> current output device. […] The pattern consists of words separated by space
> that must all be found in the string "device_name connection_name GUID".

Ejemplo de la propia documentación:
`Device: High Definition Audio Device Speakers; Benchmark`.

Línea que genera MicForge ahora:

```
Device: {32aca51c-4f63-4a50-9b73-195882c87407}
```

Solo el GUID: es una palabra que aparece en la cadena que compara EAPO, así que
no depende de cómo se llamen el dispositivo y la conexión, ni de los paréntesis
o el prefijo `2- `. Para una salida elegida a mano, la app busca su GUID en
`MMDevices\Audio\Render` y escribe la misma forma.

Comparación con el Configurator: **no se pudo obtener su línea en esta máquina**
porque la 1.4.2 no trae `Configurator.exe` (solo `DeviceSelector.exe` y
`Editor.exe`); la documentación cita un botón del Configurator que ya no existe.
La forma documentada es nombre + conexión (y el GUID es opcional), por ejemplo
`Device: razer Auriculares 2- Realtek(R) Audio {32aca…}`. Nuestra forma
(GUID solo) es un subconjunto válido de esa sintaxis. Que EAPO la acepta no es
una suposición: con esa línea escrita en `micforge_music.txt`, el tono medido
bajó 15,47 dB (punto 5).

## 4. Botón «Configurar»

Un solo botón por estado. En el estado «Sin Include» o «Sin Device» el botón
dice «Configurar»; al pulsarlo el mensaje pide confirmación («¿Añadir el Include
a config.txt? Se guarda una copia antes de modificarlo.») y el botón pasa a
«Confirmar». Al confirmar:

1. Comprueba la carpeta y el permiso de escritura.
2. Genera el Device de la salida (predeterminada o elegida).
3. Copia `config.txt` a `config.txt.micforge.bak` si no existe la copia.
4. Añade `Include: micforge_music.txt` al final.
5. Crea `micforge_music.txt` con el Device, el Preamp calculado y el perfil.
6. Guarda la configuración y lanza la comprobación automática.

Sin permiso de escritura no se eleva nada: se copia al portapapeles la línea
Device (o el Include) y se abre la carpeta con el Explorador. El texto del
estado dice qué se copió y si la carpeta se abrió.

## 5. Comprobación automática

Método (`src/audio/probe.rs`): se escribe en el archivo gestionado
`Device: {guid}` + `Preamp: -15 dB`, se espera 1,5 s a que EAPO recargue, se
reproduce un tono de 1 kHz a −20 dBFS (amplitud 0,1) en la salida elegida
durante 1,5 s y se captura el mismo endpoint por loopback de WASAPI
(`AUDCLNT_STREAMFLAGS_LOOPBACK`). Se mide la amplitud del tono con Goertzel en
ventanas de 100 ms. Se repite con `Preamp: 0 dB` y se restaura el archivo real.

Medición real (razer Auriculares, 48 kHz, loopback compartido):

| Configuración | Nivel medido |
|---|---|
| `Preamp: -15.0 dB` | −51,88 dBFS |
| `Preamp: 0.0 dB` | −36,41 dBFS |
| Diferencia | **15,47 dB** |

Conclusión empírica: **el loopback sí refleja el efecto de Equalizer APO** en
esta máquina (el APO de post-mezcla se aplica antes de la captura). Por eso la
app puede confirmar sola y mostrar «Comprobado» con la atenuación medida. El
umbral es 8 dB. Si el tono no aparece, si el delta es menor o si falla el
dispositivo, no se muestra «funciona»: se conserva la pregunta al usuario («¿El
primer tono se oyó más bajo que el segundo?») y solo «Sí» confirma.

## 6. Validación

- `cargo fmt --all -- --check`: sin cambios.
- `cargo clippy --all-targets`: sin avisos.
- `cargo test --bin micforge`: 98 pasan, 0 fallan, 1 ignorado (benchmark de
  throughput). `tests/fonts.rs`: 2. `tests/windows_icons.rs`: 1.
- Capturas: 11 estados × 7 combinaciones de tema = 77 imágenes en
  `Capturas\musica-estados\` (`<estado>-<tema>.png`). Los estados son instalar,
  sin permiso, sin Include, Include fuera del final, sin Device, sin registro,
  sin aplicar, configurado, comprobado, pregunta y restauración pendiente. Los
  temas son Aura Pizarra, Aura Cálido, Night City, Edgerunners, Gamer RGB,
  Gamer Matrix y Gamer Sangre. Las capturas se generan con
  `MICFORGE_MUSIC_STATES_DIR` en el test
  `captures_music_states_in_seven_variants`.
- Estado real de este equipo tras el arreglo: la app detecta EAPO, genera
  `Device: {…}` al abrir y deja el panel en «Aplicar»; no hace falta pegar nada.

No validado aquí:

- Instalación limpia sin Equalizer APO (el estado «no instalado» está capturado
  con datos simulados).
- Un permiso denegado real: el instalador de EAPO da control total a
  `Usuarios`, así que el estado «sin permiso» solo está simulado.
- Cambiar dispositivos desde Device Selector (pide UAC y no se automatizó).
- Otras salidas distintas de la razer y los Altavoces, modo exclusivo y ASIO.
- La comprobación sobre una salida que no sea la predeterminada en Windows.
- Pulsar los botones con ratón real sobre el lienzo de Slint: los estados se
  validaron con el test de capturas y con la lógica, no con clics automatizados.
- Reinicio/recuperación tras un cierre forzado durante la prueba.
- El camino del micrófono y el DSP: no se han tocado ni probado aquí.

## 7. Archivos tocados

- `src/music.rs`: detección de EAPO, Device por GUID, comparación de nombres con
  el prefijo `2- `, permiso de escritura, registro del APO y comprobación.
- `src/audio/probe.rs` (nuevo): tono y loopback de WASAPI.
- `src/audio/mod.rs`: declara el módulo.
- `src/ui/music_ui.rs`: estados, mensajes, acciones, flujo de configuración y
  comprobación en segundo plano.
- `src/ui/music-eq.slint`: botón único de estado, detalle y campo manual solo
  cuando no hay Device automático.
- `src/ui/mod.rs`: test de capturas de los 11 estados × 7 temas.
