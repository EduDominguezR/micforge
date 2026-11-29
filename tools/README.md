# Herramientas de compilación

Durante esta ronda no compiles `release`, `small` ni `tiny`. Si quedan artefactos antiguos de `small` o `tiny`, puedes revisar su borrado con `-Perfil` y `-WhatIf`.

- Antes de compilar o testear: `.\tools\limpiar-target.ps1 -ComprobarEspacio` avisa si `C:` tiene menos de 5 GB disponibles.
- `.\tools\limpiar-target.ps1 -WhatIf` muestra qué cachés incrementales se borrarían sin tocar `release`. Omite `-WhatIf` para hacerlo.
- `.\tools\limpiar-target.ps1 -Perfil small -WhatIf` muestra el borrado de un perfil concreto.
- `.\tools\limpiar-target.ps1 -Sweep` requiere `cargo-sweep` instalado. Se niega si existe un `release`, porque el barrido podría afectarlo.
- `.\tools\limpiar-target.ps1 -Todo` exige confirmación y es el único modo que puede borrar `release`. No borra la carpeta raíz `target`.

## Código y salida de compilación

La única copia activa del código está en `C:\Users\reyes\OneDrive\Documentos\Proyecto predeterminado\MicForge`. `C:\mfbuild\target` contiene solo resultados de compilación GNU. No pongas `target` dentro de OneDrive: la sincronización de artefactos intermedios ocupa espacio y puede bloquear archivos durante la compilación.

En PowerShell, antes de ejecutar Cargo en modo ligero:

```powershell
$env:CARGO_TARGET_DIR = "C:\mfbuild\target"
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_PROFILE_DEV_DEBUG = "0"
$env:CARGO_PROFILE_TEST_DEBUG = "0"
$env:CARGO_PROFILE_DEV_BUILD_OVERRIDE_DEBUG = "0"
```

Si `windres` falla por los espacios de la ruta, usa `M:\` como alias de OneDrive; sigue siendo el mismo disco, no otra copia. Cuando haga falta regenerar un binario GNU, desde el proyecto ejecuta `cargo +stable-x86_64-pc-windows-gnu build --release --locked`. El resultado queda en `C:\mfbuild\target\release\micforge.exe`. No es el entregable oficial MSVC: para ese entregable usa el flujo de publicación del repositorio. Si compilas con MSVC localmente, fija un `CARGO_TARGET_DIR` distinto fuera de OneDrive y no reutilices la caché GNU.
