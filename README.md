# MicForge

Procesador de micrófono para Windows 10/11. Aplica supresión de ruido, ecualización y ganancia antes de entregar la señal a OBS, Discord, Chrome u otra aplicación mediante VB-CABLE.

> **LEEME bilingüe:** el texto distribuible ES+EN (instalación, VB-CABLE, latencia, licencias, compilación) está en [`LEEME.md`](LEEME.md) y se incluye byte a byte dentro de `MicForge-Portable.zip`. Este README es la documentación técnica del repositorio.

## Valores de fábrica y configuración

| Campo | Defecto | Nota |
|---|---|---|
| `auto_start_audio` | `false` | La aplicación no captura por sí sola al abrir. |
| `auto_reconnect` | `false` | Sin reconexión automática hasta que la actives. |
| `playback_buffer_ms` | `35` | Rango efectivo 10–100 ms. Adaptativo: 35→40 solo ante descartes repetidos (confirmado en dos sesiones); vuelve a bajar tras 30 minutos de *producto* sin descartes. Esa regla de 30 minutos es del motor; las puertas de prueba de la auditoría son de 15 minutos. |

La configuración vive en `%APPDATA%\MicForge\config.toml` (guardado atómico: temporal + `sync_all` + `rename`). **`config.toml` nunca forma parte de un paquete**; solo se distribuye [`config.example.toml`](config.example.toml). El primer arranque crea la configuración desde los defectos y el código ya no copia ningún `config.toml` junto al ejecutable. Los archivos existentes conservan sus valores explícitos; las claves ausentes toman el defecto apagado (migración por ausencia, sin tocar `theme_schema`).

## Latencia: estimada, no medida

La interfaz muestra «Est. ≈N ms»: una **estimación** (trama RNNoise de 20 ms + gate acotado + lookahead + buffer objetivo + retardos WASAPI de captura y cable). No es una latencia medida de extremo a extremo; esa medición queda **NO VERIFICADA** hasta probarla con VB-CABLE/loopback o hardware. Procedimiento manual: [`docs/manual-windows-checklist.md`](docs/manual-windows-checklist.md). Ninguna cifra hardcodeada se muestra como medida.

## Configurar componentes / Component setup

Si falta algún componente, puedes usar el asistente o pulsar «Ahora no» y volver desde **Ajustes → Configurar componentes**. VB-CABLE y Equalizer APO se instalan manualmente desde sus páginas oficiales. El asistente comprueba el cable y el registro de la salida de música; no cambia el inicio de audio ni la reconexión.

If a component is missing, use the wizard or select **Not now** and reopen it from **Settings → Component setup**. Install VB-CABLE and Equalizer APO manually from their official sites. The wizard checks the cable and music output registration without changing audio startup or reconnection settings.

La instalación automática de VB-CABLE sigue desactivada hasta verificar la identidad y la protección del auxiliar que se eleva. La de Equalizer APO sigue desactivada porque el instalador oficial no tiene firma y no se verificó una interfaz de registro soportada.

Automatic VB-CABLE installation stays off until the elevated helper's identity and protection are verified. Automatic Equalizer APO installation stays off because its official installer is unsigned and a supported registration interface has not been verified.

Instrucciones / Instructions: [`LEEME.md`](LEEME.md).

## Modo aislado / Isolated mode

`MicForge.exe --aislado` desactiva la sincronización del inicio con Windows, las escrituras de Equalizer APO, la instalación con privilegios y el reinicio. Para una prueba separada, apunta `MICFORGE_CONFIG_PATH` a un TOML temporal. La bandera permite observar el registro de la salida sin modificarlo.

`MicForge.exe --aislado` disables Windows startup synchronization, Equalizer APO file writes, elevated installation, and reboot. For a separate test, point `MICFORGE_CONFIG_PATH` at a temporary TOML file. The flag allows read-only checks of output registration.

## Equalizer APO

El panel de música genera `micforge_music.txt` con escritura atómica y copia previa. Puedes retirarlo con «Restaurar» o `tools/quitar-eq-musica.ps1`. La instalación y el procesamiento reales quedan **NO VERIFICADOS**. Consulta [`LEEME.md`](LEEME.md) para registrar la salida de música.

The music panel writes `micforge_music.txt` atomically and backs up the configuration. Remove the EQ with **Restore** or `tools/quitar-eq-musica.ps1`. Real installation and audio processing are **NOT VERIFIED**. See [`LEEME.md`](LEEME.md) to register the music output.

El panel comprueba el registro y el archivo aplicado al abrirse o al cambiar de salida. Esa lectura no mide el efecto sobre el audio.

The panel checks registration and the applied file when opened or when the output changes. This check does not measure the effect on audio.

## Rendimiento y memoria

Meta: ~25 MB de Working Set, techo duro 25,67 MB en condiciones equivalentes. Las mediciones de la línea base (60 s) están en [`docs/MEMORIA.md`](docs/MEMORIA.md) etiquetadas HISTÓRICO. Protocolo *quiet* vigente: ventanas idle de 180 s intercaladas por exe (3 cada uno), misma configuración/tema/estado, volumen de sesión propio en 0 o silencio, sin guardar audio del micrófono (solo niveles/contadores), y soak de **15 minutos (900 s)** por decisión del dueño. La CPU en reposo debe tender a ~0 %.

## Compilación (Windows x64)

Rust 1.92 o posterior. En este equipo compila `stable-x86_64-pc-windows-gnu` (con `windres`); CI usa `stable-x86_64-pc-windows-msvc` con CRT estático (`.cargo/config.toml`). La salida debe vivir fuera de OneDrive (`C:\mfbuild\target`): los espacios en la ruta rompen `windres` (GNU). Véase [`tools/README.md`](tools/README.md).

```powershell
cargo fmt --all -- --check
python tools/check-text.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
```

Salida: `target/release/micforge.exe`. No uses perfiles `small`/`tiny` para la entrega.

## Estructura

| Ruta | Contenido |
|---|---|
| `src/config/mod.rs`, `config.example.toml` | Defectos, Serde y guardado atómico |
| `src/dsp/mod.rs` | Cadena DSP (paso alto, RNNoise, gate, EQ, ganancia, compresor, limitador) |
| `src/audio/wasapi.rs` | Descubrimiento WASAPI, flujos CPAL, colas SPSC y ciclo de vida del worker DSP |
| `src/ui/mod.rs` | Ventana, temas, arranque asíncrono de dispositivos, espectro Goertzel precalculado |
| `src/cable/` | Detección, descarga verificada e instalación VB-CABLE (ver Seguridad) |
| `src/music.rs`, `src/ui/music_ui.rs` | EQ de música con Equalizer APO |
| `versions.toml` | URLs oficiales y sumas fijadas cuando están disponibles |

Tres temas y siete combinaciones (Minimalist Pizarra/Cálido, Cyberpunk Night City/Edgerunners, Gamer Volt/Matrix/Rojo) con renderer por software de Slint 1.13.1. La cadena DSP no se altera por el tema.

## Licencias

MicForge no empaqueta el controlador VB-CABLE (donationware de VB-Audio: [licencia de distribución](https://vb-audio.com/Services/licensing.htm)). Las fuentes de `assets/fonts` son OFL 1.1 con su texto junto a cada TTF. El diseño de cabecera incluido es original de MicForge.

## Informar de un error

`%APPDATA%\MicForge\logs\crash.log` y `%APPDATA%\MicForge\micforge.log`, pasos de reproducción y compilación de Windows (`winver`).

## Estado de verificación

Línea base comprobada en Windows 11; la validación completa del candidato y Windows 10 siguen pendientes. Instalación real de los componentes, procesamiento con Equalizer APO y latencia de extremo a extremo: **NO VERIFICADOS**.

Baseline tested on Windows 11; full candidate validation and Windows 10 remain pending. Real component installation, Equalizer APO processing and end-to-end latency are **NOT VERIFIED**.

Hallazgos / Findings: [`docs/pendientes-auditoria.md`](docs/pendientes-auditoria.md). Decisiones / Decisions: [`docs/decisiones.md`](docs/decisiones.md).
