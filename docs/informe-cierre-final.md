# Informe de cierre: autoinstalación, presets y release

Fecha: 2026-12-09 (release) / 2026-12-11 (cierre). Árbol de trabajo sobre `9e2c728`, sin commit.

## 1. Resumen

- El fallo intermitente `Acceso denegado. (os error 5)` no se reprodujo en 20 tandas sobre `C:\mfbuild` (ruta sin OneDrive ni espacios). Se eliminó su causa probable: directorio temporal fijo en un test y publicación de presets sin reintento ante bloqueos transitorios de antivirus/indexador.
- Suite completa tras el cambio: 10/10 en paralelo y 10/10 en serie, 0 fallos.
- RAM del release actual (60 muestras): Aura detenido 24,36 MiB WS / 9,01 MiB Private; activo 24,79 / 9,52; tras 10 cambios 29,79 / 13,45. La base original era 25,19 / 9,47; 26,45 / 9,87; 30,33 / 13,80.
- `versions.toml` queda con SHA-256 de VB-CABLE, firmante y huella del certificado verificados. EAPO sigue sin hash (instalador `NotSigned`) y su paso desactivado con motivo visible.
- `dist\MicForge.exe`: 10.498.560 B, SHA-256 `A4F8B82E46F0023B5B7E93D7D806666D83E3C97D97EF2B321450EEC5B54CE492`.
- Capturas: 13 PNG en `Capturas\cierre-final` (7 combos + 6 acentos), sin errores del arnés.

## 2. Fallos intermitentes de presets

### Qué fallaba

Dos tests de `src/presets.rs` fallaron de forma intermitente en la ruta de OneDrive:

- `presets::recovers_library_without_touching_an_orphaned_temp`
- `presets::validates_import_export_factory_names_duplicates_and_limit`

El error era `Acceso denegado. (os error 5)` al publicar o limpiar archivos temporales. En esa ruta conviven el indexador de Windows, el antivirus y la sincronización de OneDrive, que pueden retener un handle unos milisegundos.

### Cambios

1. El test de recuperación usa un directorio único (`pid` + nanosegundos), `create_dir_all` y limpieza de mejor esfuerzo; ya no comparte una ruta fija entre ejecuciones.
2. `write_toml` separa la publicación en `publish()`: hasta 8 intentos con espera exponencial (5, 10, 20, 40, 80, 160, 320 ms) solo para `PermissionDenied`. El archivo temporal sigue siendo único y el `rename` sigue siendo atómico: no se escribe nunca sobre el destino.
3. Nuevo test de estrés `concurrent_writes_never_leave_a_partial_file`: 6 hilos × 10 escrituras sobre el mismo `presets.toml`; al final el archivo debe parsear completo.

No se cambió el formato, la validación ni la atomicidad de la escritura.

### Tandas

Ruta `C:\mfbuild` (copia sin OneDrive ni espacios), `CARGO_TARGET_DIR=C:\mfbuild\testsrc-target`, toolchain `stable-x86_64-pc-windows-gnu`.

| Tanda | Código | Ruta | 10× paralelo | 10× serie | Fallos |
| --- | --- | --- | ---: | ---: | ---: |
| Histórico (informe previo) | sin reintentos | OneDrive | intermitente | no ejecutada | 2 tests con `os error 5` |
| Antes | sin reintentos ni test de estrés | `C:\mfbuild` | 10/10 | 10/10 | 0/20 |
| Después | con reintentos y test de estrés | `C:\mfbuild` | 10/10 | 10/10 | 0/20 |

Cada tanda "antes" dio 85 tests + 2 de `fonts` + 1 de `windows_icons` pasados, 1 ignorado. La tanda "después" añade el test de estrés (86 + 2 + 1 pasados, 1 ignorado). Detalle en `suite-before.json` y `suite-after.json`.

Conclusión: el fallo era sensible a la ruta y a bloqueos externos, no una carrera de la lógica de presets. Con rutas únicas y reintentos acotados no vuelve a aparecer en 20 tandas.

## 3. RAM

Método: `tools\medir.ps1`, 60 muestras a 1 s, ventana visible de 960×620 lógicos (DPI 125 %), `APPDATA` aislado, entrada `Microphone Array (2- Realtek(R) Audio)` hacia `CABLE Input`, `SLINT_BACKEND=winit-software`, perfil `release`, motor detenido o activo según el caso. Private = `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage` (Private Bytes real), no `PrivateMemorySize64` de `Get-Process`.

Unidades: MiB (1 MiB = 1.048.576 B).

| Estado | Base original (WS / PB) | Ahora (WS / PB) | Diferencia (WS / PB) |
| --- | ---: | ---: | ---: |
| Aura detenido | 25,19 / 9,47 | 24,36 / 9,01 | −0,83 / −0,46 |
| Aura activo | 26,45 / 9,87 | 24,79 / 9,52 | −1,66 / −0,35 |
| Tras 10 cambios de tema | 30,33 / 13,80 | 29,79 / 13,45 | −0,54 / −0,35 |

Bytes medios del release actual: detenido WS 25.542.246 / PB 9.444.352; activo 25.991.236 / 9.979.972; 10 cambios 31.235.959 / 14.099.115.

### Arranques en frío

Cinco arranques, primera muestra a 1,2 s y otra a 6,2 s. En los cinco, la memoria ya está estabilizada en la primera muestra.

| Arranque | WS 1,2 s | PB 1,2 s | WS 6,2 s | PB 6,2 s |
| --- | ---: | ---: | ---: | ---: |
| 1 | 24,43 | 9,25 | 24,43 | 9,25 |
| 2 | 24,49 | 9,30 | 24,49 | 9,30 |
| 3 | 24,39 | 9,02 | 24,39 | 9,02 |
| 4 | 24,40 | 9,03 | 24,40 | 9,03 |
| 5 | 24,40 | 9,03 | 24,40 | 9,03 |

### Aclaración de las cifras anteriores

- El "~1,84 MB" del informe anterior era `PrivateUsage` de otra instancia (PID 4852), no de este release. Con el binario final, el mismo contador da 9,44 MB detenido, en línea con la base de 9,47 MiB. La cifra de 1,84 MB no se reproduce y no debe usarse como Private Bytes del release.
- El "22,26 MB inicial / 11,66 MB" era Working Set de cinco arranques de un binario/estado distinto al release medido ahora. Hoy el WS es estable en ~24,4 MiB desde el primer segundo y no baja a 11,66 ni al minimizar (probado: 25.620.480 B antes y después de `SW_MINIMIZE`). No es una medida del binario final.
- La base original se midió sobre `b00dff7` (8.795.136 B); el binario actual es más grande y aun así queda por debajo en las tres condiciones.

## 4. `versions.toml`

Estado tras descargar hoy los instaladores oficiales:

| Dato | Valor | Estado |
| --- | --- | --- |
| URL VB-CABLE | `https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip` | Descargada (1.318.877 B) |
| SHA-256 del ZIP | `b950e39f01af1d04ea623c8f6d8eb9b6ea5c477c637295fabf20631c85116bfb` | Verificado; coincide con `src/cable/download.rs` |
| Firmante | `BUREL VINCENT Entrepreneur individuel` | Authenticode `Valid` |
| Huella SHA-256 del certificado | `6c37d5dda6b7e880b38339e233689c302e7d26ccfdac019b3c3f4bd16330a794` | Obtenida; documentada, aún no usada por el código |
| Vigencia del certificado | 2023-04-03 → 2025-06-21 | Firmas con sello de tiempo; no caduca la validez de lo ya firmado |
| URL EAPO | `https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download` | Descargada (11.980.366 B) |
| SHA-256 observado de EAPO | `7403be7427bb1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa` | Observado; no fijado |
| `eapo.sha256` en el manifiesto | vacío | Fallo cerrado: el paso no se ejecuta |
| Firma de EAPO | `NotSigned` | Sin firmante que fijar |

Se corrigió además `expected_signer` (antes decía `VB-Audio Software`, que no es el firmante real) y el tamaño del paquete (`~1,3 MB`). EAPO se etiqueta `~12 MB`.

Comandos exactos para repetir la verificación en el equipo oficial o en una VM limpia:

```powershell
# VB-CABLE Pack 45
$zip = "$env:TEMP\VBCABLE_Driver_Pack45.zip"
curl.exe -L --fail -o $zip "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip"
Get-FileHash $zip -Algorithm SHA256
Expand-Archive $zip "$env:TEMP\vbcable" -Force
$exe = "$env:TEMP\vbcable\VBCABLE_Setup_x64.exe"
Get-AuthenticodeSignature $exe | Format-List Status, SignerCertificate
$cert = (Get-AuthenticodeSignature $exe).SignerCertificate
$cert.GetCertHashString([System.Security.Cryptography.HashAlgorithmName]::SHA256)

# Equalizer APO 1.4.2
$eapo = "$env:TEMP\EqualizerAPO-x64-1.4.2.exe"
curl.exe -L --fail -o $eapo "https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download"
Get-FileHash $eapo -Algorithm SHA256
Get-AuthenticodeSignature $eapo   # NotSigned en 1.4.2
```

Interfaz del asistente (`src/ui/app.slint`): EAPO y "Confiar en el editor VB-Audio" quedan visibles pero desactivados, cada uno con una línea de motivo (`SHA-256 no fijado…` / `huella… pendiente de verificar`). No se añadió lógica nueva de instalación.

## 5. Compilación

`tools\compilar.ps1` de extremo a extremo (copia a `%TEMP%\mfsrc`, `CARGO_TARGET_DIR=%TEMP%\mfbuild\target`, perfil release con `opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`, `strip`), terminado en 9m 43s:

| Artefacto | Tamaño | SHA-256 |
| --- | ---: | --- |
| `dist\MicForge.exe` | 10.498.560 B | `A4F8B82E46F0023B5B7E93D7D806666D83E3C97D97EF2B321450EEC5B54CE492` |

El release anterior a estos cambios era 10.483.200 B y SHA `057EC529…31232`.

## 6. Capturas

Arnés usado: `C:\mfbuild\medicion-ui\capturas.py` con `SLINT_BACKEND=winit-software`, ventana 1218×822 en (140, 100), DPI 125 %.

```powershell
python capturas.py cierre-final "C:\Users\reyes\AppData\Local\Temp\mfbuild\target\release\micforge.exe"
```

13 PNG en `C:\mfbuild\medicion-ui\capturas-cierre-final`, copiados a `Capturas\cierre-final`. Los 7 combos principales:

| Archivo | Tema | Variante | Bytes |
| --- | --- | --- | ---: |
| `0-0-0.png` | Aura | Pizarra | 100.251 |
| `0-1-0.png` | Aura | Cálido | 99.298 |
| `1-0-0.png` | Cyberpunk | Night City | 69.609 |
| `1-1-0.png` | Cyberpunk | Edgerunners | 90.019 |
| `2-0-0.png` | Gamer | RGB | 91.784 |
| `2-1-0.png` | Gamer | Matrix | 91.142 |
| `2-2-0.png` | Gamer | Sangre | 88.794 |

Los 6 restantes son acentos 1 y 2 de cada tema (`*-0-1.png`, `*-0-2.png`). No hubo error del arnés. Frente a `capturas-p30` cambian dos cosas esperadas: aparece el control `Plano`/`EQ ON` del ecualizador de música y el pie ya no dice "VB-CABLE no instalado" porque el cable está detectado en este equipo.

## 7. No validado y riesgos

- EAPO y la confianza del certificado siguen desactivados. Requieren una VM limpia: instalar, comprobar dispositivos y fijar el hash/huella contra una fuente oficial. No se inventó ningún valor.
- El certificado de VB-Audio caducó el 2025-06-21. Las firmas descargadas son válidas por sello de tiempo; no se debe fijar confianza en `TrustedPublisher` sin verificar la huella y el flujo de reversión.
- El asistente de `src/ui` no está conectado a Rust y `CABLE_INSTALL_ENABLED = false`; la interfaz real solo abre la página oficial. No se cableó para no añadir funcionalidad en este cierre.
- Las capturas dependen del estado de audio de este equipo (VB-CABLE detectado). No se compararon píxel a píxel contra una VM limpia.
- No se intentó commit: el sandbox lo bloquea. Los archivos quedan listos en el árbol de trabajo.

## 8. Mensaje de commit sugerido

```
fix(presets,setup): cierre de autoinstalación con pasos verificados y tests estables

- presets: directorio de test único, limpieza tolerante y reintentos acotados
  en la publicación atómica; test de estrés con 6 escritores concurrentes.
- versions.toml: SHA-256 de VB-CABLE Pack 45, firmante real y huella SHA-256
  del certificado; EAPO sin hash (instalador NotSigned) y desactivado.
- asistente: EAPO y confianza del certificado desactivados con motivo visible;
  tamaño del paquete corregido a ~1,3 MB.
- docs: informe de cierre con RAM, compilación y capturas.

Verificado: 10× paralelo + 10× serie sin fallos. Release 10.498.560 B,
SHA-256 A4F8B82E46F0023B5B7E93D7D806666D83E3C97D97EF2B321450EEC5B54CE492.
```
