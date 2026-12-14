# Informe de Verificación: Autoinstalación MicForge

## 1. Compilación y tests (desde copia sin espacios `%TEMP%\mfsrc`)
- `cargo fmt --check`: **superado** (0 diferencias).
- `cargo clippy --all-targets -- -D warnings`: **superado** (0 errores, 0 warnings).
- `cargo test`: **83 superados**, **1 ignorado** (`tests::dsp_throughput_benchmark`), **2 fallos preexistentes** en `presets` (`presets::recovers_library_without_touching_an_orphaned_temp` y `presets::tests::validates_import_export_factory_names_duplicates_and_limit` por `Acceso denegado. (os error 5)`).
- Todos los **7 tests de `setup::tests::*`** y `cable::setup_lease_stays_held_after_a_rejected_acquisition` **superados**.

## 2. Revisión de seguridad
- **Hash de EAPO (fallo cerrado)**: `validate_pinned_sha256` rechaza cadenas vacías, marcadores o hashes que no sean 64 dígitos hexadecimales (`eapo_hash_fails_closed_when_missing_empty_or_placeholder`).
- **Certificado VB-Audio (`VbCableTrustCert`)**: `validate_thumbprint` exige huella SHA-1 exacta de 40 dígitos hexadecimales y rechaza nombres (`vbcable_trust_cert_uses_exact_thumbprint_never_name`). Opción desactivada por defecto (`setup-trust-vb-cert: false`).
- **Aislamiento del paso elevado**: `parse_elevated_steps` acepta solo identificadores fijos y rechaza rutas/URLs (`elevated_step_rejects_paths_urls_and_unknown_ids`, `elevated_step_ignores_config_and_uses_embedded_manifest_only`).
- **Staging**: ACL restringida a `SYSTEM` y `Administrators` en `src/cable/install.rs` (`create_protected_directory`) y limpieza automática en `Drop`.

## 3. Preset `"Mic bajo (boost)"` y EAPO por defecto
- Confirmado en [src/presets.rs](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/presets.rs#L466-L467): `+12 dB`, `high-pass 80 Hz`, `ruido 70 %`, `gate -45/-50 dB`, `compresor 3:1`.
- Confirmado `setup-install-eapo: false` y `setup-eapo-available: false` por defecto en [src/ui/app.slint](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/src/ui/app.slint).

## 4. RAM en Release y Guion VM
- **RAM Release** (mediana de 5 arranques de `micforge.exe` en `%TEMP%\mfbuild\target\release`): **11.66 MB** (muestras: `22.26, 11.65, 11.66, 11.65, 11.66` MB).
- **Guion de prueba en VM**: [docs/prueba-vm.md](file:///c:/Users/reyes/OneDrive/Documentos/Proyecto%20predeterminado/MicForge/docs/prueba-vm.md).
- **Pendiente de entorno interactivo**: capturas visuales de los 7 combos de tema del asistente y ejecución del guion en VM limpia con instantánea.
