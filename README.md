# MicForge

Procesador de micrófono para Windows 10/11. Aplica supresión de ruido, ecualización y ganancia antes de entregar la señal a OBS, Discord, Chrome u otra aplicación mediante VB-CABLE.

Consulta el [registro de cambios](CHANGELOG.md) y la [guía de compilación local](tools/README.md). En este equipo, el código activo está en OneDrive y la salida de compilación se guarda fuera de la sincronización, en `C:\mfbuild\target`.

## Primera parte · estructura, temas y deslizador

| Ruta | Contenido |
| --- | --- |
| `Cargo.toml`, `Cargo.lock`, `build.rs` | Dependencias fijadas, perfil release y compilación de Slint |
| `src/config/mod.rs`, `config.example.toml` | Defaults, configuración Serde y guardado automático con debounce de 420 ms |
| `src/ui/app.slint`, `src/ui/theme.slint` | Ventana y propiedades globales de color, forma y tipografía |
| `src/ui/slider.slint` | Deslizador por tema con gesto y teclado |
| `src/ui/theme.rs`, `assets/` | Paletas y carga bajo demanda de las marcas del tema |
| `src/dsp/mod.rs` | Cadena DSP, parámetros atómicos y pruebas |
| `src/audio/wasapi.rs` | Descubrimiento WASAPI, flujos CPAL, remuestreo y colas SPSC |

Slint utiliza Winit y renderer por software. Los biseles usan imágenes pequeñas y los gráficos se dibujan en CPU en superficies transparentes de 384 × 128. La aplicación retira de la interfaz la referencia a la imagen anterior al cambiar de tema. Slint administra su caché interno.

- **Minimalist · Acoustic Studio** ofrece Pizarra y Cálido, con Terracota, Salvia o Cielo como acento dominante.
- **Cyberpunk** ofrece Night City y Edgerunners, con nombres temáticos en los controles.
- **Gamer · Aero-DSP** ofrece Volt, Matrix y Rojo. El borde del previo responde a la salida en ocho niveles. La rejilla de fondo es estática.

Opcionalmente coloca arte propio para uso personal en `assets/cyberpunk/`. Se buscan `night-city.svg` y `edgerunners.svg`, con PNG del mismo nombre como segunda opción. Cada marca admite hasta 256 KiB y 512 × 512 px. Las marcas incluidas son diseños originales de MicForge.

## Segunda parte · cadena DSP y telemetría

1. Paso alto de segundo orden a 80 Hz.
2. RNNoise, mono a 48 kHz y bloques de 480 muestras.
3. Gate con histéresis, ataque, hold, release y retardo corto para que la apertura anticipe el inicio de la palabra.
4. EQ de cinco bandas con filtros shelving en los extremos y peaking en el centro. La curva muestra la respuesta conjunta.
5. Ganancia de 0 a +20 dB.
6. Compresión con umbral, ratio, ataque, release y compensación.
7. Limitador con lookahead y techo de pico de muestra de −1 dBFS por defecto. El último clamp después del remuestreo protege el mismo techo cuando la etapa está activa.

Los bypass son individuales. La interfaz ajusta ganancia, EQ, umbral de apertura del gate y bypass durante el procesamiento. El deslizador del gate conserva la separación respecto al umbral de cierre. Frecuencias y Q del EQ, tiempos dinámicos, umbral de cierre y techo del limitador se pueden configurar en `config.toml`. Reinicia la aplicación tras editarlo.

En captura y salida se usan buffers reservados antes del streaming y colas SPSC. El hilo DSP precalienta los planes FFT de RNNoise en su propio contexto antes de que empiece la captura. Cuando espera muestras, duerme brevemente. La interfaz consume instantáneas a unos 30 FPS y calcula el espectro a partir de la señal de salida. Si se minimiza la ventana, el audio sigue procesándose y se suspenden las actualizaciones visuales.

## Tercera parte · compilación y ruta VB-CABLE

Requisitos en Windows. Rust estable 1.92 o posterior, el toolchain MSVC con Visual Studio Build Tools para C++ y Windows SDK. Instala la carga de trabajo de escritorio C++ y el SDK de Windows en el equipo de compilación.

Desde la carpeta `MicForge` en PowerShell:

```powershell
cargo build --release --locked
.\target\release\micforge.exe
```

MicForge guarda la configuración en `%APPDATA%\MicForge\config.toml`. Si ese archivo no existe, el primer arranque puede copiar allí un `config.toml` ubicado junto al ejecutable. Usa `config.example.toml` como plantilla.

1. Selecciona tu micrófono físico y pulsa **Iniciar**. Si VB-CABLE está instalado, MicForge propone **CABLE Input** como salida.
2. En Discord, Chrome u OBS selecciona **CABLE Output** como dispositivo de entrada. Si la aplicación receptora tiene ganancia automática o supresión adicional, ajusta esos controles al comparar la señal.
3. Para monitorizar, selecciona tus audífonos y activa **Escucharme**. El monitor arranca desactivado en cada sesión.
4. Para un micrófono muy bajo, baja el umbral de apertura si el gate permanece cerrado al hablar. Después ajusta la ganancia mientras observas el nivel de salida y la reducción del compresor.

La aplicación abre cada endpoint por WASAPI compartido. Remuestrea entradas que no operan a 48 kHz y adapta cada salida a su propio reloj. Si el dispositivo se pierde, muestra el estado y permite actualizar la lista y volver a iniciar.

## Cuarta parte · efectos y verificación

El efecto Sandevistan superpone dos trazas previas cuando la voz supera −32 dBFS. El aviso RGB se activa por saturación de entrada física, incluso si el limitador protege la salida. El encabezado Cyberpunk y el indicador de ajuste usan aparición por caracteres.

```powershell
cargo fmt --all -- --check
cargo test --locked
```

Las pruebas cubren el techo del limitador, la curva plana del EQ, los límites de configuración, el procesamiento DSP sin asignaciones tras el precalentamiento y el dibujo por software de las siete variantes. Para comprobar VB-CABLE, latencia, RAM y comportamiento al desconectar dispositivos se requiere una sesión en Windows. En el Administrador de tareas usa la columna Memoria para medir en reposo y durante procesamiento con medidores activos. Las metas vigentes y el protocolo de comparación están en MEMORIA.md.

## Ejecutable autocontenido y VB-CABLE

En Windows x64 abre una terminal de desarrollador de Visual Studio. Selecciona Rust MSVC x64 con `rustup override set stable-x86_64-pc-windows-msvc` y ejecuta `cargo build --release --locked`. El resultado es `target/release/micforge.exe`. El perfil release usa `opt-level = "s"` y LTO. El build incrusta el icono y los recursos de la interfaz. MSVC enlaza su CRT de forma estática.

El ejecutable de `dist/Auditoria-GNU/` es de auditoría, no oficial. No sustituye a una compilación oficial validada por CI con MSVC.

Copia solo el EXE a una carpeta vacía y ejecútalo desde allí. Verifica el icono en Explorer y los temas. Solo el equipo de compilación necesita Cargo. Para las pruebas de VB-CABLE en una VM, usa el [checklist de Windows](docs/manual-windows-checklist.md).

## Licencia de VB-CABLE

MicForge no empaqueta ni redistribuye el controlador VB-CABLE. El paquete se obtiene por separado de VB-Audio.

La instalación y desinstalación integradas quedan desactivadas hasta validar el auxiliar elevado de la fase 2b. Desde [VB-Audio](https://vb-audio.com/Cable/), descarga VB-CABLE y extrae el ZIP completo. Desde la carpeta extraída ejecuta `VBCABLE_Setup_x64.exe` como administrador, selecciona **Install Driver** o **Remove Driver** y, al volver a MicForge, pulsa **Actualizar**.

VB-CABLE es de [VB-Audio](https://vb-audio.com/Cable/) y se ofrece como donationware. La [licencia de distribución de VB-Audio](https://vb-audio.com/Services/licensing.htm) describe las condiciones aplicables. Windows conserva sus verificaciones de firma y confianza.

## Configuración de audio y diagnóstico

El colchón objetivo de reproducción es de 35 ms y sube solo hasta 40 ms si aparecen descartes de cable; tras 30 minutos sin descartes de cable baja de 5 en 5 ms hasta 35. `audio.playback_buffer_ms` acepta valores efectivos de 10 a 100 ms. La latencia de la interfaz suma 20 ms de formación y solapamiento de RNNoise, gate, limitador, colchón y los retardos que informa CPAL para WASAPI. Es una estimación de la ruta hasta el endpoint de salida. La latencia de OBS o Discord y la cola real pueden cambiar.

**Medir RAM** también muestra descartes de captura, pausas de captura de al menos 20 ms y subalimentaciones/descartes de las colas de salida y monitor. Los contadores se reinician al abrir un motor nuevo. `audio.strongest_channel` selecciona un canal con envolvente y margen contra alternancias. El promedio sigue siendo el valor predeterminado. `audio.auto_reconnect` reintenta cada 5 s ante un fallo cuando se activa. Activarlo puede reanudar el envío automáticamente.

Las opciones de inicio automático, procesamiento al abrir, minimizar a bandeja y atajo global Ctrl+Mayús+M están desactivadas de fábrica. Haz clic en el icono de bandeja para restaurar. Para cambiar la ruta, detén el motor. Los presets de EQ y micrófono se aplican en vivo. Cambiar el lookahead requiere reiniciar el motor.

`dsp.denoise_strength` controla la mezcla seco/limpio (1 = 100 %). `dsp.gate_use_vad` habilita la asistencia de voz de RNNoise y queda desactivado por defecto. Los diagnósticos se escriben en `%APPDATA%\MicForge\micforge.log` y los fallos en `%APPDATA%\MicForge\logs\crash.log`.

### Remuestreo de referencia

Prueba sintética con senos coherentes a 1 y 8 kHz, descartando el primer segundo, con ajuste de amplitud y fase de la fundamental. El límite de regresión es −60 dB THD+N.

| Ruta | 1 kHz | 8 kHz |
|---|---:|---:|
| 44,1 → 48 kHz | −97,8 dB | −78,3 dB |
| 96 → 48 kHz | −223,8 dB | −119,2 dB |

El resultado de −223,8 dB está cerca del piso numérico de la resta de potencias de esta prueba de seno. Estas cifras describen la simulación del filtro, sin hardware.

Para comprobar el instalador manualmente, extrae el ZIP oficial y abre **Propiedades → Firmas digitales → Detalles** de `VBCABLE_Setup_x64.exe`. También puedes ejecutar `Get-AuthenticodeSignature .\VBCABLE_Setup_x64.exe | Format-List Status,SignerCertificate` en PowerShell. El firmante del paquete fijado es **BUREL VINCENT Entrepreneur individuel**. La integración valida el ZIP completo y el firmante. Solo si Windows informa revocación inaccesible por falta de conexión, vuelve a validar la firma sin la consulta de revocación y presenta un aviso. El certificado se inspeccionó desde el paquete en Linux. UAC y la cadena de confianza de Windows requieren una prueba nativa.

Para comparar tamaño y memoria, usa `cargo build --locked --profile tiny` para `opt-level = "z"` o `--profile small` para `opt-level = 2` sin LTO. El script `tools/medir.ps1` acepta `release`, `small` y `tiny`.

### Arranque, bandeja y recuperación

El inicio con Windows pasa `--minimized`. Con **Minimizar a bandeja** activo, MicForge arranca oculto. Una segunda apertura intenta restaurar la primera ventana. En la bandeja, el icono tachado y el texto indican que el micrófono está silenciado. El menú permite abrir, silenciar, iniciar o detener y salir. **Cerrar a bandeja** se puede activar por separado y está desactivado de fábrica.

El arranque automático y la reconexión opcional usan esperas de 2, 5, 10 y 30 s y se mantienen en 30 s para intentos posteriores. El botón **Cancelar reintentos** termina la racha y permite volver a iniciar manualmente. El cable sube el colchón efectivo en pasos de 5 ms si se observan tres descartes de cable en 10 s, con tope de adaptación de 40 ms. Guarda una subida solo cuando se repite en una segunda sesión, y baja 5 ms tras 30 min sin descartes de cable. Respeta un colchón manual superior a 40 ms. El diagnóstico muestra el valor efectivo.

## Pruebas manuales en Windows pendientes

- Confirmar CI verde y verificar el ejecutable publicado por tag con `SHA256SUMS`.
- Procesar durante 30 minutos con CPU cargada y observar contadores, latencia y cambios de colchón.
- Desconectar y volver a conectar un micrófono USB con MicForge minimizado. Verificar recuperación y cancelación manual.
- Verificar arranque oculto, segunda instancia, menú, reinicio de Explorer, icono silenciado y atajo Ctrl+Mayús+M.
- Instalar VB-CABLE en una VM limpia con UAC aceptado y cancelado, sin internet y desde usuario estándar con credenciales de otro administrador.
- Medir latencia real por loopback y RAM con `tools/medir.ps1`.

## Presets y personalización

Elige un preset en **Ecualizador** o en el panel de micrófono. El botón **⋯** junto a cada selector permite guardar una copia de los ajustes actuales, guardar cambios en un preset propio, renombrar, duplicar y eliminar. Eliminar o reemplazar un preset por nombre requiere confirmación. Los perfiles de fábrica se pueden duplicar. **Restablecer de fábrica** recupera el perfil de fábrica de origen si estaba seleccionado. Desde un preset propio o sin origen, aplica **Plano** para EQ o **Dinámico** para micrófono.

Los ajustes modificados siguen en `config.toml`. El archivo conserva el nombre seleccionado y el estado **Modificado**. Si falta el preset, el selector queda en **Personalizado** y los valores DSP actuales siguen activos. Si editas un perfil de fábrica, el selector muestra **Personalizado · Modificado**. Los siete perfiles de micrófono de fábrica conservan el perfil de EQ seleccionado y sus cinco ganancias. Un preset de micrófono de usuario solo cambia esas ganancias si se guardó con **Incluir el EQ actual al guardar**; el gestor indica si la selección incluye EQ. Un preset de EQ solo cambia las ganancias. Los perfiles respetan las frecuencias, Q y los bypass actuales. El paso alto cambia suavemente en vivo junto con los demás parámetros del preset. El lookahead conserva su ajuste actual.

En Windows, la biblioteca se guarda de forma atómica en `presets.toml`, junto a `config.toml` en `%APPDATA%\MicForge`. Admite 64 presets de usuario por tipo. Si está corrupta, MicForge la conserva y habilita los perfiles de fábrica.

Para transferir presets, selecciona uno guardado y escribe la **ruta completa** de un archivo `.toml` nuevo en **Exportar**. En el otro equipo abre el gestor del mismo tipo, escribe la ruta al archivo y pulsa **Importar**. La importación valida los valores y rechaza nombres repetidos. Para exportar ajustes personalizados o cambios sin guardar, guárdalos primero.

### Ecualizador de fábrica

Ganancias dB para 100 Hz, 330 Hz, 1 kHz, 3,3 kHz y 8,5 kHz. Son puntos de partida para calibrar a oído con tu micrófono.

| Perfil | 100 Hz | 330 Hz | 1 kHz | 3,3 kHz | 8,5 kHz |
|---|---:|---:|---:|---:|---:|
| Plano | 0 | 0 | 0 | 0 | 0 |
| Voz clara | −3 | −2 | 0 | +2,5 | +1,5 |
| Streaming cálido | +1,5 | −1,5 | 0 | +2 | +1 |
| Podcast/locución | +2 | −1 | 0 | +1,5 | +0,5 |
| Micrófono oscuro o apagado | −4 | −3 | +1 | +4 | +3 |
| Laptop/auriculares | −6 | −3 | +1 | +3 | +2 |
| Competitivo | −6 | −3 | +1 | +3 | 0 |
| Reducir sibilancia | −4 | −2 | 0 | +1 | −3 |

### Micrófono de fábrica

Ganancia, gate, umbral y techo en dB. Los siete perfiles usan **+2 dB** de compensación. Sala ruidosa usa **8/120 ms** de ataque/liberación.

| Perfil | Ganancia | HPF | RNNoise | Gate abre/cierra | Compresor umbral, ratio, ataque/liberación ms | Techo |
|---|---:|---:|---:|---|---|---:|
| Mic bajo (boost) | +12 | 80 Hz | 70 % | −45/−50 | −18, 3:1, 8/120 | −1 |
| Dinámico | +10 | 80 Hz | 70 % | −42/−48 | −18, 3:1, 6/120 | −1 |
| Condensador USB | +3 | 100 Hz | 100 % | −50/−56 | −20, 2,5:1, 8/140 | −1,5 |
| Auriculares/headset | +12 | 120 Hz | 100 % | −38/−44 | −16, 4:1, 5/100 | −2 |
| Laptop integrado | +14 | 140 Hz | 100 % | −36/−42 | −16, 4:1, 5/110 | −2 |
| Streaming | +6 | 90 Hz | 85 % | −46/−52 | −18, 3:1, 8/160 | −1,5 |
| Sala ruidosa | +8 | 120 Hz | 100 % | −34/−42 | −18, 3:1, 8/120 | −2 |

## Consola Cyberpunk

El tema tiene dos estilos, **Night City** y **Edgerunners**. Los valores antiguos de Arasaka y Militech se migran a Night City. El botón del encabezado alterna estilos. El selector de tema permite volver a Minimalist o Gamer. La consola muestra las frecuencias de EQ configuradas, el nivel real de entrada y una estimación de latencia cuando está disponible. Debajo de la consola quedan todos los ajustes de ruta, presets, efectos y arranque.

**Test Cyberpsychosis** muestra durante 600 ms el aviso, la separación RGB y una señal visual de prueba. El medidor y el audio siguen conectados a la ruta real. Tab enfoca los controles. Los selectores se abren con Enter o Espacio, las flechas recorren la lista abierta, Enter confirma y Esc cierra. Los faders y perillas aceptan flechas, Inicio, Fin, Re Pág y Av Pág. Los selectores se despliegan hacia arriba si falta espacio debajo.

Las fuentes de la consola son subconjuntos OFL de Rajdhani, Share Tech Mono, Orbitron y Noto Sans JP. Los nombres internos se cambiaron para los subconjuntos derivados. Los originales se obtuvieron de google/fonts y el script de regeneración es `tools/subset-cyber-fonts.sh`.

### Verificación visual pendiente en Windows

Comprueba 100, 125, 150 y 200 % con cambios de monitor en vivo. La ventana tiene un tamaño inicial de 960×620. Prueba Tab y rueda a 820×540, así como la lista de Audífonos con más de seis dispositivos. Verifica las etiquetas japonesas y mide CPU con señal activa y RAM con `tools/medir.ps1`.

### Diferencias visuales frente a las referencias

Las capturas nativas priorizan legibilidad a 960×720. Conservan la distribución EQ/preamp y sitúan la configuración debajo. El acabado usa bordes nítidos y mosaicos discretos para que el renderer por software evite desenfoques y capas animadas. Los emblemas son de MicForge y Orbitron sustituye la tipografía de display del mockup. Al lado de la respuesta de EQ se pueden ver trazas de señal real. La interfaz utiliza las frecuencias configuradas y procesa a 48 kHz, de acuerdo con el motor.


## Acoustic Studio y Aero-DSP

Los tres temas colocan las barras de presets junto al ecualizador y al micrófono. **⋯** abre el gestor, que separa el perfil actual, las acciones de biblioteca y la importación o exportación. El nombre completo se conserva en el selector y en el gestor. El control **Colchón ambiental** ajusta la mezcla de RNNoise de 0 a 100 %. El umbral del gate de Aura sigue en **Ruta de audio**.

La insignia del tema ocupa su propio espacio en la cabecera. Slint comparte tokens de color, foco y espaciado; Cyberpunk y Gamer usan relleno sólido en sus deslizadores horizontales. Ajustes avanzados y Presets muestran una barra temática solo si el contenido desborda. En Avanzado, **Volver** queda fijo y Tab muestra el control enfocado. En ambos paneles puedes usar la rueda, arrastrar el tirador o hacer clic en el carril.

El esquema de tema se guarda en `config.toml`. La migración traduce rosa a Terracota, azul a Cielo y verde a Salvia. Pizarra y Cálido conservan los índices oscuro y claro. Volt reemplaza RGB sin modificar Matrix ni Rojo en configuraciones existentes. No interviene en el DSP.

### Comparación con las referencias HTML

Se usaron los HTML adjuntos y las capturas de referencia proporcionadas. Chromium no pudo abrir una nueva sesión en el entorno de pruebas, por lo que el archivo de capturas contiene las salidas del renderer nativo de Slint.

- Aura conserva las superficies redondeadas, las cinco tiras verticales, el vúmetro de 18 perlas y el mute en cápsula. La curva muestra la respuesta DSP calculada, con relleno de tres colores y una capa de señal tenue mientras procesa. Los efectos se limitan a la gráfica y a controles individuales.
- Aero conserva el contraste de chasis, el visor cuadriculado, los diales metálicos y la tecla MIC KILL. La rejilla del encabezado y los tornillos son decorativos. El movimiento de la tecla y la caída de color de los segmentos son transiciones simples. La frecuencia y la latencia provienen de MicForge.
- La geometría nativa simplifica las esquinas octogonales, las sombras, los rebotes y las estelas de los HTML. Se conserva la gestión de presets y los ajustes avanzados debajo de los paneles, ausentes en los prototipos.
- `MICFORGE_TEST_PREVIEW_DIR` hace que la prueba del renderer guarde capturas de las siete variantes, incluidas las combinaciones de acento de Aura, a 960 × 720 y 1280 × 800. Cada combinación muestra señal sintética con y sin mute.

### Pruebas manuales en Windows para los temas nuevos

- Verificar las fuentes, los tooltips, el foco mediante Tab y la alineación a escalas de 125 %, 150 % y 200 %.
- Probar el micrófono WASAPI, el mute y los presets con salida real a VB-CABLE. Repetir con la ventana minimizada.
- Medir CPU con señal, en reposo y minimizado. Registrar Working Set y Private Bytes con `tools/medir.ps1` y tamaño del EXE en bytes. Mantener el mismo dispositivo, preset, escala y tamaño de ventana para comparar con la versión anterior.
