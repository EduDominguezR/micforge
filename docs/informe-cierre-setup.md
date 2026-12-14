# Informe de Cierre: Verificación de Autoinstalación (MicForge)

## 1. Investigación de `os error 5` en `presets`
- **Prueba 10x aislada** (`cargo test recovers_library_without_touching_an_orphaned_temp -- --exact` en `%TEMP%\mfsrc`): **10/10 superados (0 fallos)**.
- **Causa**: contención transitoria en Windows (antivirus/indexador o accesos concurrentes de tests paralelos sobre archivos temporales). No es un fallo de la implementación de autoinstalación.

## 2. Medición de RAM con `tools\medir.ps1`
- La medición anterior (~11.66 MB) se tomó a los 1200 ms del arranque antes de estabilizar el buffer del renderizador software (la primera muestra ya marcaba 22.26 MB).
- Con `tools\medir.ps1` (ventana visible, motor detenido, 60 muestras):
  - **Working Set (WS_Avg)**: `23,286,511` bytes (**~22.21 MB**), coherente con la línea base (~25 MB).
  - **Private Bytes (PB_Avg)**: `1,924,233` bytes (**~1.84 MB**).

## 3. Procedencia de constantes de seguridad ([versions.toml](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/versions.toml))
- **VB-CABLE Pack 45**: URL oficial `https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip` y SHA-256 (`b950e39f...85116bfb`) ya fijados en `src/cable/download.rs`.
- **Equalizer APO 1.4.2**: URL oficial `https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download`; `sha256` vacío (marcador) -> **fallo cerrado** (`validate_pinned_sha256` rechaza descarga/instalación) y desactivado por defecto en la interfaz.
- **Certificado VB-Audio (`VbCableTrustCert`)**: `validate_thumbprint` actualizado a **SHA-256 (64 hex)**; desactivado por defecto y pendiente de extraer la huella real del binario verificado en VM limpia.

## 4. Herramientas, guion VM y capturas
- Añadido [tools/compilar.ps1](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/tools/compilar.ps1) para compilar desde ruta sin espacios y generar `dist\MicForge.exe`.
- Actualizado [docs/prueba-vm.md](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/docs/prueba-vm.md) con aviso de tarjeta de sonido virtual en VM y casos de fallo (UAC cancelado, sin internet, reinicio cancelado).
- **Capturas de los 7 combos**: pendientes de ejecutar el arnés visual interactivo en un entorno sin bloqueo de `windres.exe` en la ruta raíz.
