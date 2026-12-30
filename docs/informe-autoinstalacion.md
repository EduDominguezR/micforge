# Informe de Implementación: Instalación y Configuración Automática (MicForge)

## Estado vigente, ronda 2

La instalación automática está desactivada para ambos componentes. VB-CABLE identifica la preparación por GUID, recrea la extracción en una carpeta protegida y verifica el ZIP y todos los hashes antes de la ejecución. La identidad y protección del auxiliar elevado del portable siguen sin demostrarse. La suma de Equalizer APO 1.4.2 se verificó con la descarga oficial y figura en `versions.toml`; su instalador no tiene firma Authenticode y no se verificó un método de registro por CLI soportado.

El asistente ofrece «Ahora no», reapertura, comprobación guiada y botones explícitos de reinicio para el estado simulado. No hay cuenta atrás ni opción para modificar `TrustedPublisher`. Los valores de inicio de audio y reconexión se preservan. `--aislado` bloquea la instalación, la elevación y el reinicio; las pruebas no ejecutan esos pasos. Véase [la revisión de seguridad vigente](vb-cable-seguridad.md).

## Historial de implementación

## 1. Resumen de lo implementado
- **Manifiesto embebido ([versions.toml](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/versions.toml))**:
  - `vbcable`: Pack 45 (`https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip`), SHA-256 fijado (`b950e39f01af1d04ea623c8f6d8eb9b6ea5c477c637295fabf20631c85116bfb`), firmante esperado `VB-Audio Software`.
  - `eapo`: Equalizer APO 1.4.2 (`https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download`), pendiente de fijar SHA-256 en VM limpia antes de habilitar descarga automática.
- **Módulo de configuración y orquestación ([src/setup.rs](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/setup.rs), [src/config/mod.rs](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/config/mod.rs), [src/main.rs](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/main.rs))**:
  - Sección `[setup]` con `#[serde(default)]` (`completed`, `pending_post_reboot`, `trusted_vb_cert_installed`, `vbcable_installed_by_micforge`, `eapo_installed_by_micforge`, `dismissed`).
  - `--elevated-step <id1,id2,...>`: acepta únicamente identificadores fijos (`VbCableTrustCert`, `VbCableInstall`, `EapoInstall`, `VbCableUninstall`, `VbCableUntrustCert`), rechazando cualquier ruta o URL.
  - Staging en `%ProgramData%\MicForge\staging\<guid>` con ACL restringida a `SYSTEM` y `Administrators`, descarga con `curl.exe` de `System32`, verificación SHA-256 y Authenticode, y limpieza automática al finalizar.
  - Reanudación tras reinicio mediante `RunOnce` (`--post-reboot`).
  - Autoconfiguración sin preguntar (`apply_auto_config`): micrófono = predeterminado de Windows (nunca `CABLE Output`), salida = `CABLE Input`, preset `"Mic bajo (boost)"`, dispositivo de música = salida predeterminada, `auto_reconnect = true`, `auto_start_audio = true`.
  - **Equalizer APO (condicional)**: `Configurator.exe` no dispone de CLI documentada para selección de dispositivos; por tanto, el paso queda semiautomático (instrucciones claras para marcar solo el dispositivo de salida y desmarcar micrófonos/`CABLE Input`/`CABLE Output`). No se escribe en el registro de dispositivos de audio.
- **Interfaz del asistente ([src/ui/app.slint](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/ui/app.slint))**:
  - Overlay persistente en la raíz (`z: 185`, sin `PopupWindow`, sin `Path`, sin gradientes radiales), reutilizando los tokens de tema (`Aura`, `Cyberpunk`, `Gamer`).
  - Pantalla de consentimiento con casillas (VB-CABLE, EAPO condicional, certificado opcional desactivado por defecto), progreso, paso semiautomático EAPO, cuenta atrás de reinicio (15 s con "Cancelar") y pantalla final "Listo" con instrucción para Discord/OBS y botón "Abrir Sonido".

## 2. Verificación ejecutada
- `cargo fmt --check`: superado (código de salida 0).
- `cargo check --all-targets`: bloqueado en este entorno por `windres.exe` al compilar `build.rs` debido al espacio en la ruta del workspace (`Proyecto predeterminado`).

## 3. Lo NO validado (requiere prueba en VM limpia con instantánea)
- Descarga e instalación real de **VB-CABLE** y **Equalizer APO** en un Windows limpio.
- Diálogos reales de Windows (UAC, diálogo de seguridad del driver, reinicio real y reanudación tras `RunOnce --post-reboot`).
- Instalación y reversión real del certificado de editor **VB-Audio** en `TrustedPublisher`.
- Fijación del hash SHA-256 real de `EqualizerAPO-x64-1.4.2.exe` en `versions.toml`.
- Capturas en los 3 temas (7 combos) y medición de RAM en release (pendientes de entorno sin bloqueo de `windres.exe`).

> [!IMPORTANT]
> Debes probar el flujo completo (instalación real de VB-CABLE/EAPO, diálogos de Windows, reinicio y certificado de editor) en una **máquina virtual (VM) limpia con instantánea** antes de distribuir.
