# Herramientas de compilación

Usa el perfil de desarrollo durante el cierre. Reserva `release` para la entrega aprobada; no generes `small` ni `tiny`.

## Empaquetado (Parte F)

- `tools\crear-instalador.ps1` sincroniza el código a `C:\mfbuild\work` y compila allí con GNU. Prepara los ZIP y las sumas en `%TEMP%\opencode\micforge\candidato-*`. El portable incluye el EXE, `config.example.toml`, `LEEME.md` sin conversiones y las licencias de fuentes. El ZIP de fuentes incluye `.cargo/config.toml` y solo rutas de trabajo versionadas de la lista permitida.
- `-Executable` permite preparar los ZIP desde un ejecutable ya compilado para el árbol actual. `-WithInstaller` pide además la compilación opcional con Inno Setup 6. Ninguna opción reemplaza `dist`; la publicación se decide después de verificar los paquetes y superar las pruebas, con copia y suma del portable anterior.
- El `target\` local del repo (artefacto regenerable dentro de OneDrive) no forma parte de ningún paquete y se retira en el cierre por la whitelist de disco.
- Las mediciones históricas bajo `docs\mediciones\` se conservan etiquetadas HISTÓRICO; los CSV de la raíz no se empaquetan.

- Antes de compilar o testear: `.\tools\limpiar-target.ps1 -ComprobarEspacio` avisa si `C:` tiene menos de 5 GB disponibles.
- `.\tools\limpiar-target.ps1 -WhatIf` muestra qué cachés incrementales se borrarían sin tocar `release`. Omite `-WhatIf` para hacerlo.
- `.\tools\limpiar-target.ps1 -Perfil small -WhatIf` muestra el borrado de un perfil concreto.
- `.\tools\limpiar-target.ps1 -Sweep` requiere `cargo-sweep` instalado. Se niega si existe un `release`, porque el barrido podría afectarlo.
- `.\tools\limpiar-target.ps1 -Todo` exige confirmación y es el único modo que puede borrar `release`. No borra la carpeta raíz `target`.

## Código y salida de compilación

La única copia activa del código está en `C:\Users\reyes\OneDrive\Documentos\Proyecto predeterminado\MicForge`. `C:\mfbuild\target\debug` contiene el binario y los artefactos intermedios GNU; `C:\mfbuild\target\release` se reserva para una compilación aprobada. No pongas `target` dentro de OneDrive: la sincronización de artefactos intermedios ocupa espacio y puede bloquear archivos durante la compilación.

En PowerShell, antes de ejecutar Cargo en modo ligero:

```powershell
$env:CARGO_TARGET_DIR = "C:\mfbuild\target"
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_PROFILE_DEV_DEBUG = "0"
$env:CARGO_PROFILE_TEST_DEBUG = "0"
$env:CARGO_PROFILE_DEV_BUILD_OVERRIDE_DEBUG = "0"
```

Si `windres` falla por los espacios de la ruta, usa `M:\` como alias del proyecto de OneDrive; sigue siendo el mismo código, no otra copia. Para regenerar el binario de desarrollo GNU, ejecuta `cargo +stable-x86_64-pc-windows-gnu build --locked` desde ese alias; la salida es `C:\mfbuild\target\debug\micforge.exe`.

## Entregable MSVC local

Se necesitan Visual Studio Build Tools 2022 con **Desarrollo para el escritorio con C++** (MSVC x64 y Windows SDK), además del toolchain de Rust `stable-x86_64-pc-windows-msvc`. Si falta alguno, pide autorización antes de instalarlo. La presencia del toolchain de Rust no implica que estén disponibles el enlazador de MSVC ni el SDK.

Con la entrega autorizada, al menos 6 GiB libres en `C:` y el entorno ligero anterior en una consola **Developer PowerShell for VS 2022** para x64:

```powershell
Set-Location -LiteralPath 'C:\Users\reyes\OneDrive\Documentos\Proyecto predeterminado\MicForge'
Get-Command cl.exe, link.exe, rc.exe
cargo +stable-x86_64-pc-windows-msvc build --release --locked
```

El binario queda en `C:\mfbuild\target\release\micforge.exe`. Entrega solo ese archivo y su SHA-256, obtenido con `Get-FileHash -Algorithm SHA256 -LiteralPath 'C:\mfbuild\target\release\micforge.exe'`. Para CI, `ci.yml` ejecuta la compilación MSVC en cada push o pull request de un repositorio GitHub con Actions habilitado.

Para este cierre, la entrega se hará en el runner Windows de GitHub cuando se conecte el repositorio privado. El workflow selecciona `stable-x86_64-pc-windows-msvc`, con el CRT estático configurado en el repositorio, y ejecuta:

```powershell
cargo fmt --all -- --check
python tools/check-text.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

El workflow sube `target/release/micforge.exe` como artefacto `MicForge-Windows-x64`. Estos comandos describen el CI; no requieren instalar Build Tools ni compilar `release` en este equipo.

## Diagnóstico

- `python tools/contrast.py [--cyberpunk]`: calcula contraste WCAG de las muestras históricas, incluidos los estados de Cyberpunk con la opción indicada.
- `python tools/font_families.py [--glyphs] [FUENTE ...]`: muestra las familias y, opcionalmente, los puntos Unicode; requiere `fontTools`.
- `python tools/check-text.py`: detecta errores de codificación en el código y la documentación activos, sin alterar copias históricas.
- `tools/archivo/`: conserva scripts históricos, no forma parte de la compilación.
