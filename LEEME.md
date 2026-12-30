# MicForge — LEEME / README

Procesador de micrófono para Windows 10/11. Aplica supresión de ruido (RNNoise), ecualización y ganancia antes de entregar la señal a OBS, Discord, Chrome u otra aplicación mediante VB-CABLE. Compilación Rust 1.92, Slint 1.13.1 (renderer por software) y WASAPI compartido.

## Español

### Instalación (portable)
1. Descomprime `MicForge-Portable.zip` en una carpeta vacía.
2. Ejecuta `MicForge.exe`. La primera vez crea `%APPDATA%\MicForge\config.toml` desde los valores de fábrica (sin arrancar audio por sí solo) y `presets.toml` junto a esa configuración.
3. Para restablecer valores, copia `config.example.toml` a `%APPDATA%\MicForge\config.toml` o borra ese archivo y vuelve a abrir la aplicación.

Valores de fábrica: `auto_start_audio = false`, `auto_reconnect = false`, `playback_buffer_ms = 35` (rango efectivo 10–100 ms; el buffer adaptativo sube 35→40 solo ante descartes repetidos en dos sesiones y vuelve a bajar tras 30 minutos de producto sin descartes —regla del motor, no de prueba—; las puertas de prueba de esta auditoría son de 15 minutos). Si ya tenías una configuración, tus valores explícitos se conservan; solo las claves ausentes toman el defecto apagado.

### Uso básico
Por defecto la aplicación **no** procesa audio al abrir: pulsa **Iniciar** tras seleccionar el micrófono físico. En Discord/Chrome/OBS selecciona **CABLE Output** como entrada. El monitor (Escucharme) arranca desactivado en cada sesión. Puedes omitir el asistente con «Ahora no» y volver desde **Ajustes → Configurar componentes**.

### VB-CABLE
La instalación automática está desactivada. Si no aparecen CABLE Input y CABLE Output, descarga el Pack 45 desde [VB-Audio](https://vb-audio.com/Cable/), extrae todo el ZIP y sigue las indicaciones del proveedor para instalarlo. Después pulsa **Reintentar** en el asistente o **Actualizar** en Ajustes. Para desinstalar, usa *Remove Driver* del instalador oficial. Instalación, desinstalación, UAC y reinicio reales: **NO VERIFICADOS**.

Falta verificar la identidad y la protección del auxiliar elevado. La prueba del cable distingue entre ausencia de voz, silencio del procesamiento y ausencia de señal en la captura.

### Modo aislado
`MicForge.exe --aislado` desactiva la sincronización del inicio con Windows, las escrituras de Equalizer APO, la instalación con privilegios y el reinicio. Usa `MICFORGE_CONFIG_PATH` con un TOML temporal para que la prueba tenga su propia configuración.

### Latencia
La interfaz muestra «Est. ≈N ms»: es una **estimación** (trama RNNoise de 20 ms + gate + lookahead + buffer objetivo + retardos WASAPI de captura y cable). No es una medición. La latencia real de extremo a extremo (micrófono→altavoces) queda NO VERIFICADA hasta probarla con VB-CABLE/loopback o hardware; el procedimiento está en `docs/manual-windows-checklist.md` de la distribución de fuentes.

### Rendimiento y memoria
Meta: ~25 MB de Working Set, techo duro 25,67 MB en condiciones equivalentes. Las cifras históricas (60 s, binario anterior) están en `docs/MEMORIA.md` etiquetadas HISTÓRICO; el protocolo vigente usa ventanas idle de 180 s entrelazadas y soak de 15 minutos. En reposo la CPU debe tender a ~0 %.

### Equalizer APO
La instalación es manual. Sigue la [guía oficial](https://sourceforge.net/p/equalizerapo/wiki/Documentation/) y registra solo la salida física de música en Device Selector. El asistente comprueba el registro de la salida; la instalación y el procesamiento reales quedan **NO VERIFICADOS**. El panel de música escribe `micforge_music.txt` con copia previa de `config.txt`. Puedes retirarlo con «Restaurar» o `tools\quitar-eq-musica.ps1`.

El instalador oficial no tiene firma y no se verificó una interfaz de registro soportada.

Al abrir el panel o cambiar de salida se comprueba su registro y el perfil aplicado. La comprobación no reproduce tonos ni mide el efecto sobre el audio.

### Compilar desde fuentes (Windows x64)
Rust 1.92 (stable). En este equipo el toolchain que compila es `stable-x86_64-pc-windows-gnu` (con `windres`); en CI se usa `stable-x86_64-pc-windows-msvc` (CRT estático vía `.cargo/config.toml`). Desde la raíz del proyecto en PowerShell:

```powershell
cargo fmt --all -- --check
python tools/check-text.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
```

La salida de compilación debe vivir fuera de OneDrive (`C:\mfbuild\target`): la ruta con espacios rompe `windres` (GNU). Salida: `target/release/micforge.exe`.

### Licencias
MicForge no empaqueta el controlador VB-CABLE (donationware de VB-Audio; ver [licencia de distribución](https://vb-audio.com/Services/licensing.htm)). Las fuentes en `assets/fonts` son OFL (SIL Open Font License 1.1); cada familia incluye su texto OFL junto al TTF (Barlow Condensed, Chakra Petch, Noto Sans JP, Orbitron, Plus Jakarta Sans, Rajdhani, Share Tech Mono, Space Grotesk, Teko y los subconjuntos Cyber/JP derivados). Los diseños de cabecera incluidos son originales de MicForge.

### Informar de un error
Adjunta `%APPDATA%\MicForge\logs\crash.log` y `%APPDATA%\MicForge\micforge.log`, los pasos para reproducir y la compilación de Windows (`winver`). Las pruebas manuales en Windows están en `docs/manual-windows-checklist.md`.

### Puertas de prueba vigentes
El protocolo exige soaks de **900 s** y ventanas de reposo de 180 s. La línea base se comprobó en Windows 11; la validación completa del candidato y Windows 10 están pendientes.

---

## English

### Installation (portable)
1. Unzip `MicForge-Portable.zip` into an empty folder.
2. Run `MicForge.exe`. On first launch it creates `%APPDATA%\MicForge\config.toml` from factory defaults (it does not start audio by itself) and `presets.toml` next to it.
3. To reset values, copy `config.example.toml` to `%APPDATA%\MicForge\config.toml` or delete that file and reopen the app.

Factory defaults: `auto_start_audio = false`, `auto_reconnect = false`, `playback_buffer_ms = 35` (effective range 10–100 ms; the adaptive buffer rises 35→40 only after repeated drops across two sessions and lowers again after 30 product-minutes without drops — engine rule, not a test gate; this audit's test gates are 15 minutes). Existing explicit values are preserved; only missing keys take the off default.

### Basic use
By default the app does **not** process audio on open: press **Start** after selecting your physical microphone. In Discord/Chrome/OBS select **CABLE Output** as input. Monitoring (Listen to this device) starts disabled every session. Select **Not now** to skip the wizard and reopen it from **Settings → Component setup**.

### VB-CABLE
Automatic installation is disabled. If CABLE Input and CABLE Output are missing, download Pack 45 from [VB-Audio](https://vb-audio.com/Cable/), extract the full ZIP, and follow the vendor's instructions to install it. Then select **Retry** in the wizard or **Refresh** in Settings. To uninstall, use *Remove Driver* in the official installer. Real installation, removal, UAC and reboot are **NOT VERIFIED**.

The elevated helper's identity and protection still need verification. The cable test distinguishes between no voice input, silent processing, and no signal on the recording endpoint.

### Isolated mode
`MicForge.exe --aislado` disables Windows startup synchronization, Equalizer APO file writes, elevated installation, and reboot. Point `MICFORGE_CONFIG_PATH` to a temporary TOML file to give the test its own configuration.

### Latency
The UI shows "Est. ≈N ms": it is an **estimate** (20 ms RNNoise frame + gate + lookahead + target buffer + WASAPI capture/cable delays). It is not a measurement. Real end-to-end latency (mic→speakers) remains NOT VERIFIED until tested with VB-CABLE/loopback or hardware; the procedure is in `docs/manual-windows-checklist.md` in the source distribution.

### Performance and memory
Target: ~25 MB Working Set, hard ceiling 25.67 MB under equivalent conditions. Historical figures (60 s, previous binary) are in `docs/MEMORIA.md` labelled HISTÓRICO; the current protocol uses interleaved 180 s idle windows and a 15-minute soak. At idle CPU should tend to ~0 %.

### Equalizer APO
Install manually. Follow the [official guide](https://sourceforge.net/p/equalizerapo/wiki/Documentation/) and register only the physical music output in Device Selector. The wizard checks output registration; real installation and audio processing are **NOT VERIFIED**. The music panel writes `micforge_music.txt` and backs up `config.txt`. Remove the EQ with **Restore** or `tools\quitar-eq-musica.ps1`.

The official installer is unsigned, and a supported registration interface has not been verified.

Opening the panel or changing the output checks its registration and applied profile. This check neither plays tones nor measures the effect on audio.

### Build from source (Windows x64)
Rust 1.92 (stable). On this machine the compiling toolchain is `stable-x86_64-pc-windows-gnu` (with `windres`); CI uses `stable-x86_64-pc-windows-msvc` (static CRT via `.cargo/config.toml`). From the project root in PowerShell:

```powershell
cargo fmt --all -- --check
python tools/check-text.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
```

Build output must live outside OneDrive (`C:\mfbuild\target`): spaces in the path break `windres` (GNU). Output: `target/release/micforge.exe`.

### Licenses
MicForge does not bundle the VB-CABLE driver (VB-Audio donationware; see [distribution license](https://vb-audio.com/Services/licensing.htm)). Fonts in `assets/fonts` are OFL (SIL Open Font License 1.1); each family ships its OFL text next to the TTF (Barlow Condensed, Chakra Petch, Noto Sans JP, Orbitron, Plus Jakarta Sans, Rajdhani, Share Tech Mono, Space Grotesk, Teko and the derived Cyber/JP subsets). Bundled header artwork is original MicForge design.

### Reporting a bug
Attach `%APPDATA%\MicForge\logs\crash.log` and `%APPDATA%\MicForge\micforge.log`, reproduction steps and your Windows build (`winver`). Manual Windows tests are in `docs/manual-windows-checklist.md`.

### Current test gates
The protocol requires **900-second** soaks and 180-second idle windows. The baseline was tested on Windows 11; full candidate validation and Windows 10 remain pending.
