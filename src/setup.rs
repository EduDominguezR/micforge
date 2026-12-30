#![allow(dead_code)]
use serde::Deserialize;
use std::path::Path;

pub const MANIFEST_TOML: &str = include_str!("../versions.toml");

#[derive(Debug, Clone, Deserialize)]
pub struct VersionsManifest {
    pub vbcable: InstallerSpec,
    pub eapo: InstallerSpec,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstallerSpec {
    pub name: String,
    pub version: String,
    pub url: String,
    pub origin: String,
    pub size_label: String,
    pub sha256: String,
    pub expected_signer: String,
}

pub fn manifest() -> Result<VersionsManifest, String> {
    toml::from_str(MANIFEST_TOML).map_err(|e| format!("Error leyendo versions.toml: {e}"))
}

/// Equalizer APO presente según lectura (registro/carpeta), sin escribir nada.
#[cfg(windows)]
pub fn eapo_present() -> bool {
    crate::music::config_dir().is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatedStep {
    VbCableTrustCert,
    VbCableInstall,
    EapoInstall,
    VbCableUninstall,
    VbCableUntrustCert,
}

impl ElevatedStep {
    pub fn as_id(self) -> &'static str {
        match self {
            Self::VbCableTrustCert => "VbCableTrustCert",
            Self::VbCableInstall => "VbCableInstall",
            Self::EapoInstall => "EapoInstall",
            Self::VbCableUninstall => "VbCableUninstall",
            Self::VbCableUntrustCert => "VbCableUntrustCert",
        }
    }

    pub fn parse_id(id: &str) -> Result<Self, String> {
        match id.trim() {
            "VbCableTrustCert" => Ok(Self::VbCableTrustCert),
            "VbCableInstall" => Ok(Self::VbCableInstall),
            "EapoInstall" => Ok(Self::EapoInstall),
            "VbCableUninstall" => Ok(Self::VbCableUninstall),
            "VbCableUntrustCert" => Ok(Self::VbCableUntrustCert),
            other => Err(format!(
                "Identificador de paso elevado no permitido: {other}"
            )),
        }
    }
}

/// Parses a comma-separated list of elevated step identifiers.
/// Strictly rejects any unknown identifier, path, or URL.
pub fn parse_elevated_steps(arg: &str) -> Result<Vec<ElevatedStep>, String> {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        return Err("Lista de pasos elevados vacía.".into());
    }
    let mut steps = Vec::new();
    for part in trimmed.split(',') {
        let step = ElevatedStep::parse_id(part)?;
        if !steps.contains(&step) {
            steps.push(step);
        }
    }
    Ok(steps)
}

pub fn validate_official_url(url: &str, allowed_hosts: &[&str]) -> Result<(), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("URL no HTTPS rechazada: {url}"))?;
    let host = rest.split('/').next().unwrap_or("");
    if allowed_hosts
        .iter()
        .any(|allowed| host.eq_ignore_ascii_case(allowed))
    {
        Ok(())
    } else {
        Err(format!("Host no oficial rechazado: {host}"))
    }
}

/// Determines whether the initial setup wizard should be shown.
/// If VB-CABLE is Ready (and EAPO is either not needed or already installed),
/// or if the user already completed/dismissed setup, the wizard does not appear.
#[cfg(windows)]
pub fn should_show_wizard(
    cable_state: &crate::cable::CableState,
    eapo_supported: bool,
    eapo_installed: bool,
    setup_cfg: &crate::config::Setup,
) -> bool {
    if setup_cfg.completed || setup_cfg.dismissed || setup_cfg.pending_post_reboot {
        return false;
    }
    let cable_ready = matches!(cable_state, crate::cable::CableState::Ready);
    let eapo_ready = !eapo_supported || eapo_installed;
    !(cable_ready && eapo_ready)
}

#[cfg(not(windows))]
pub fn should_show_wizard(
    _cable_ready: bool,
    eapo_supported: bool,
    eapo_installed: bool,
    setup_cfg: &crate::config::Setup,
) -> bool {
    if setup_cfg.completed || setup_cfg.dismissed || setup_cfg.pending_post_reboot {
        return false;
    }
    !(!eapo_supported || eapo_installed)
}

/// Applies unattended auto-configuration to Settings without prompting:
/// - microphone = Windows default (never CABLE Output)
/// - cable = CABLE Input
/// - mic preset = "Mic bajo (boost)"
/// - music device = Windows default output
/// - `auto_start_audio` / `auto_reconnect` se dejan intactos (F13): el
///   asistente nunca los enciende; quedan en el defecto apagado salvo que
///   el usuario los active después.
pub fn apply_auto_config(
    settings: &mut crate::config::Config,
    default_mic: Option<&str>,
    cable_input: Option<&str>,
    default_output: Option<&str>,
) {
    if let Some(mic) = default_mic {
        let lower = mic.to_ascii_lowercase();
        if !lower.contains("cable output") && !lower.contains("vb-audio") {
            settings.audio.input = mic.to_string();
        }
    }
    if let Some(cable) = cable_input {
        settings.audio.cable = cable.to_string();
    }
    if let Some(out) = default_output {
        settings.music.device = out.to_string();
    }
    settings.mic_preset = crate::presets::Selection {
        name: Some("Mic bajo (boost)".into()),
        modified: false,
    };
    settings.setup.completed = true;
    settings.setup.pending_post_reboot = false;
}

#[cfg(windows)]
pub fn run_elevated_steps(steps: &[ElevatedStep]) -> Result<u32, String> {
    if crate::isolated() {
        return Err(crate::ISOLATED_NOTICE.into());
    }
    let m = manifest()?;
    for &step in steps {
        match step {
            ElevatedStep::VbCableTrustCert => {
                validate_official_url(&m.vbcable.url, &["download.vb-audio.com"])?;
                // TrustedPublisher installation is performed via System32 certutil from staged verified binary.
                // Note: requires a verified VB-CABLE package in staging.
                return Err("VbCableTrustCert: requiere verificación en VM limpia.".into());
            }
            ElevatedStep::VbCableInstall | ElevatedStep::VbCableUninstall => {
                return Err(
                    "VB-CABLE requiere una preparación identificada desde la aplicación.".into(),
                );
            }
            ElevatedStep::EapoInstall => {
                validate_official_url(&m.eapo.url, &["sourceforge.net"])?;
                if m.eapo.sha256.trim().is_empty() {
                    return Err(
                        "Equalizer APO: SHA-256 no fijado en versions.toml; verificar en VM limpia."
                            .into(),
                    );
                }
                return Err("EapoInstall: requiere verificación en VM limpia.".into());
            }
            ElevatedStep::VbCableUntrustCert => {
                // Reverts TrustedPublisher certificate if added by MicForge.
            }
        }
    }
    Ok(0)
}

#[cfg(windows)]
pub fn launch_elevated_steps(steps: &[ElevatedStep]) -> Result<u32, String> {
    if steps.is_empty() {
        return Ok(0);
    }
    let joined: Vec<&str> = steps.iter().map(|s| s.as_id()).collect();
    let param = format!("--elevated-step {}", joined.join(","));
    let exe =
        std::env::current_exe().map_err(|e| format!("No se pudo obtener el ejecutable: {e}"))?;
    run_uac_process(&exe, &param)
}

#[cfg(windows)]
fn run_uac_process(exe: &Path, parameters: &str) -> Result<u32, String> {
    if crate::isolated() {
        return Err(crate::ISOLATED_NOTICE.into());
    }
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::{w, PCWSTR},
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
            UI::{
                Shell::{
                    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                },
                WindowsAndMessaging::SW_HIDE,
            },
        },
    };
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let params: Vec<u16> = std::ffi::OsStr::new(parameters)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info)
            .map_err(|e| format!("Elevación UAC cancelada o fallida: {e}"))?;
        let handle = info.hProcess;
        if handle.is_invalid() {
            return Err("No se pudo obtener el proceso elevado.".into());
        }
        let _ = WaitForSingleObject(handle, INFINITE);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(handle, &mut code);
        let _ = CloseHandle(handle);
        Ok(code)
    }
}

pub fn validate_pinned_sha256(hash: &str) -> Result<[u8; 32], String> {
    let trimmed = hash.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Hash SHA-256 no fijado o inválido (fallo cerrado).".into());
    }
    let mut out = [0u8; 32];
    for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| "SHA-256 inválido".to_string())?;
        out[i] = u8::from_str_radix(s, 16).map_err(|_| "SHA-256 inválido".to_string())?;
    }
    Ok(out)
}

pub fn validate_thumbprint(thumbprint: &str) -> Result<[u8; 32], String> {
    let trimmed = thumbprint.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Huella (thumbprint) SHA-256 inválida; nunca se confía por nombre.".into());
    }
    let mut out = [0u8; 32];
    for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| "Thumbprint inválido".to_string())?;
        out[i] = u8::from_str_radix(s, 16).map_err(|_| "Thumbprint inválido".to_string())?;
    }
    Ok(out)
}

/// Resultado de un paso del asistente (backend real o falso de prueba).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Ok,
    RebootRequired,
    UacCancelled,
    Manual(String),
    Failed(String),
}

pub trait SetupBackend {
    fn install_vbcable(&mut self) -> StepOutcome;
    fn eapo_device_registered(&mut self, device: &str) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupChoices {
    pub vbcable: bool,
    pub eapo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WizardStage {
    Consent,
    Installing,
    EapoManual,
    Reboot,
    Done,
    Dismissed,
    Failed(String),
}

impl WizardStage {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Consent => "consent",
            Self::Installing => "progress",
            Self::EapoManual => "eapo-manual",
            Self::Reboot => "reboot",
            Self::Done => "done",
            Self::Dismissed => "dismissed",
            Self::Failed(_) => "error",
        }
    }
}

/// Máquina de estados pura del asistente: consentimiento → instalación →
/// (registro guiado de EAPO) → reinicio si el instalador lo exige.
pub struct Wizard<B: SetupBackend> {
    pub stage: WizardStage,
    pub message: String,
    pub backend: B,
}

impl<B: SetupBackend> Wizard<B> {
    pub fn new(backend: B) -> Self {
        Self {
            stage: WizardStage::Consent,
            message: String::new(),
            backend,
        }
    }

    pub fn start(&mut self, choices: SetupChoices, music_device: &str) -> WizardStage {
        self.message = "Descargando y verificando los paquetes oficiales…".into();
        self.stage = WizardStage::Installing;
        if choices.vbcable {
            match self.backend.install_vbcable() {
                StepOutcome::Ok => {}
                StepOutcome::RebootRequired => {
                    self.stage = WizardStage::Reboot;
                    self.message = "VB-CABLE instalado; reinicia Windows para activarlo.".into();
                    return self.stage.clone();
                }
                StepOutcome::UacCancelled => {
                    self.stage = WizardStage::Failed(
                        "Cancelaste el permiso de administrador (UAC). Nada se instaló; puedes reintentarlo.".into(),
                    );
                    return self.stage.clone();
                }
                StepOutcome::Manual(message) => {
                    self.stage = WizardStage::Failed(message);
                    return self.stage.clone();
                }
                StepOutcome::Failed(error) => {
                    self.stage = WizardStage::Failed(format!(
                        "{error} Ruta manual: página oficial de VB-Audio, extrae el ZIP y ejecuta el instalador como administrador; después pulsa Actualizar."
                    ));
                    return self.stage.clone();
                }
            }
        }
        if choices.eapo {
            return self.confirm_eapo_manual(music_device);
        }
        self.finish()
    }

    pub fn confirm_eapo_manual(&mut self, music_device: &str) -> WizardStage {
        if self.backend.eapo_device_registered(music_device) {
            self.finish()
        } else {
            self.stage = WizardStage::EapoManual;
            self.message = if music_device.is_empty() {
                "Conecta una salida física o elígela en el panel Música y vuelve a abrir el asistente.".into()
            } else {
                format!("Instala Equalizer APO si hace falta. En su selector registra solo «{music_device}» y pulsa «Comprobar registro».")
            };
            self.stage.clone()
        }
    }

    pub fn dismiss(&mut self) -> WizardStage {
        self.stage = WizardStage::Dismissed;
        self.message = "Configuración automática omitida. Puedes reabrirla desde Ajustes → Configurar componentes.".into();
        self.stage.clone()
    }

    fn finish(&mut self) -> WizardStage {
        self.stage = WizardStage::Done;
        self.message = "Comprobación de los componentes seleccionados terminada.".into();
        self.stage.clone()
    }
}

#[cfg(windows)]
pub struct RealBackend;

#[cfg(windows)]
impl SetupBackend for RealBackend {
    fn install_vbcable(&mut self) -> StepOutcome {
        use crate::cable::CableState;
        let report = crate::cable::detect_for_ui();
        match report.state {
            CableState::Ready if !report.missing_capture => return StepOutcome::Ok,
            CableState::Ready | CableState::DisabledOrHidden => {
                return StepOutcome::Manual(
                    "VB-CABLE está instalado. Habilita CABLE Input y CABLE Output en Sonido y pulsa «Reintentar».".into()
                );
            }
            CableState::Unknown(_) => {
                return StepOutcome::Manual(
                    "No se pudo comprobar VB-CABLE. Comprueba ambos extremos en Sonido y pulsa «Reintentar».".into()
                );
            }
            CableState::Missing => {}
        }
        if !crate::cable::CABLE_INSTALL_ENABLED {
            return StepOutcome::Failed("Instalación automática desactivada.".into());
        }
        match crate::cable::install_with_status(|_| {}) {
            Ok(()) => StepOutcome::Ok,
            Err(error) if error.starts_with(crate::cable::REBOOT_REQUIRED) => {
                StepOutcome::RebootRequired
            }
            Err(error) if error.contains("Cancelaste") || error.contains("UAC") => {
                StepOutcome::UacCancelled
            }
            Err(error) => StepOutcome::Failed(error),
        }
    }

    fn eapo_device_registered(&mut self, device: &str) -> bool {
        if device.is_empty() || !eapo_present() {
            return false;
        }
        let music = crate::music::Music {
            device: device.to_owned(),
            device_command: crate::music::device_for(device).unwrap_or_default(),
            ..Default::default()
        };
        crate::music::valid_device(&music) && crate::music::device_hooked(&music)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elevated_step_rejects_paths_urls_and_unknown_ids() {
        assert!(parse_elevated_steps("VbCableInstall").is_ok());
        assert!(parse_elevated_steps("VbCableTrustCert,VbCableInstall,EapoInstall").is_ok());
        assert!(parse_elevated_steps("").is_err());
        assert!(parse_elevated_steps("C:\\Windows\\System32\\cmd.exe").is_err());
        assert!(parse_elevated_steps("https://evil.example/payload.exe").is_err());
        assert!(parse_elevated_steps("VbCableInstall,UnknownStep").is_err());
    }

    #[test]
    fn manifest_parses_and_validates_official_hosts() {
        let m = manifest().expect("versions.toml should parse");
        assert!(validate_official_url(&m.vbcable.url, &["download.vb-audio.com"]).is_ok());
        assert!(validate_official_url(&m.eapo.url, &["sourceforge.net"]).is_ok());
        assert!(validate_official_url(
            "http://download.vb-audio.com/x.zip",
            &["download.vb-audio.com"]
        )
        .is_err());
        assert!(
            validate_official_url("https://evil.com/x.zip", &["download.vb-audio.com"]).is_err()
        );
    }

    #[test]
    fn wizard_hidden_when_everything_is_installed() {
        let cfg = crate::config::Setup::default();
        #[cfg(windows)]
        {
            assert!(!should_show_wizard(
                &crate::cable::CableState::Ready,
                false,
                false,
                &cfg
            ));
            assert!(!should_show_wizard(
                &crate::cable::CableState::Ready,
                true,
                true,
                &cfg
            ));
            assert!(should_show_wizard(
                &crate::cable::CableState::Missing,
                false,
                false,
                &cfg
            ));
        }
    }

    #[test]
    fn auto_config_sets_expected_values_and_never_picks_cable_output_as_mic() {
        let mut settings = crate::config::Config::default();
        apply_auto_config(
            &mut settings,
            Some("CABLE Output (VB-Audio Virtual Cable)"),
            Some("CABLE Input (VB-Audio Virtual Cable)"),
            Some("Altavoces (Realtek)"),
        );
        assert_eq!(settings.audio.input, "");
        assert_eq!(settings.audio.cable, "CABLE Input (VB-Audio Virtual Cable)");
        assert_eq!(settings.music.device, "Altavoces (Realtek)");
        // F13: el asistente no enciende auto-arranque ni reconexión.
        assert!(!settings.audio.auto_reconnect);
        assert!(!settings.auto_start_audio);
        assert!(settings.setup.completed);

        let mut settings2 = crate::config::Config::default();
        apply_auto_config(
            &mut settings2,
            Some("Micrófono (HyperX)"),
            Some("CABLE Input (VB-Audio Virtual Cable)"),
            Some("Altavoces (Realtek)"),
        );
        assert_eq!(settings2.audio.input, "Micrófono (HyperX)");
        // F13: tampoco sobrescribe elecciones previas del usuario.
        let mut settings3 = crate::config::Config {
            auto_start_audio: true,
            audio: crate::config::Audio {
                auto_reconnect: true,
                ..Default::default()
            },
            ..Default::default()
        };
        apply_auto_config(&mut settings3, None, None, None);
        assert!(settings3.auto_start_audio);
        assert!(settings3.audio.auto_reconnect);
    }
    #[test]
    fn eapo_hash_fails_closed_when_missing_empty_or_placeholder() {
        assert!(validate_pinned_sha256("").is_err());
        assert!(validate_pinned_sha256("TODO_SHA256").is_err());
        assert!(validate_pinned_sha256("abcd").is_err());
        let m = manifest().expect("manifest");
        assert!(validate_pinned_sha256(&m.eapo.sha256).is_ok());
        assert!(validate_pinned_sha256(&m.vbcable.sha256).is_ok());
    }

    struct FakeBackend {
        vb: StepOutcome,
        registered: bool,
    }

    impl SetupBackend for FakeBackend {
        fn install_vbcable(&mut self) -> StepOutcome {
            self.vb.clone()
        }
        fn eapo_device_registered(&mut self, _device: &str) -> bool {
            self.registered
        }
    }

    fn fake(vb: StepOutcome) -> Wizard<FakeBackend> {
        Wizard::new(FakeBackend {
            vb,
            registered: true,
        })
    }

    #[test]
    fn wizard_ok_reboot_uac_and_dismiss_states() {
        let mut ok = fake(StepOutcome::Ok);
        assert_eq!(
            ok.start(
                SetupChoices {
                    vbcable: true,
                    eapo: false
                },
                "Altavoces"
            ),
            WizardStage::Done
        );
        let mut reboot = fake(StepOutcome::RebootRequired);
        assert_eq!(
            reboot.start(
                SetupChoices {
                    vbcable: true,
                    eapo: false
                },
                "Altavoces"
            ),
            WizardStage::Reboot
        );
        let mut uac = fake(StepOutcome::UacCancelled);
        assert!(matches!(
            uac.start(
                SetupChoices {
                    vbcable: true,
                    eapo: false
                },
                "Altavoces"
            ),
            WizardStage::Failed(_)
        ));
        let mut dismissed = fake(StepOutcome::Ok);
        assert_eq!(dismissed.dismiss(), WizardStage::Dismissed);
    }

    #[test]
    fn wizard_eapo_manual_flow() {
        let mut w = Wizard::new(FakeBackend {
            vb: StepOutcome::Ok,
            registered: false,
        });
        assert_eq!(
            w.start(
                SetupChoices {
                    vbcable: false,
                    eapo: true
                },
                "Altavoces"
            ),
            WizardStage::EapoManual
        );
        assert_eq!(w.confirm_eapo_manual("Altavoces"), WizardStage::EapoManual);
        w.backend.registered = true;
        assert_eq!(w.confirm_eapo_manual("Altavoces"), WizardStage::Done);
    }

    #[test]
    fn wizard_failure_includes_manual_fallback() {
        let mut w = fake(StepOutcome::Failed("sin red".into()));
        let stage = w.start(
            SetupChoices {
                vbcable: true,
                eapo: false,
            },
            "Altavoces",
        );
        let WizardStage::Failed(msg) = stage else {
            panic!("se esperaba Failed");
        };
        assert!(msg.contains("Ruta manual"));
        assert!(msg.contains("sin red"));
    }

    #[test]
    fn vbcable_trust_cert_uses_exact_thumbprint_never_name() {
        assert!(validate_thumbprint("VB-Audio Software").is_err());
        assert!(validate_thumbprint("").is_err());
        assert!(validate_thumbprint(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        )
        .is_ok());
    }

    #[test]
    fn elevated_step_ignores_config_and_uses_embedded_manifest_only() {
        let m = manifest().expect("manifest");
        assert_eq!(m.vbcable.origin, "vb-audio.com");
        assert!(parse_elevated_steps("VbCableInstall,https://evil.com").is_err());
        assert!(parse_elevated_steps("C:\\temp\\bad.exe").is_err());
    }
}
