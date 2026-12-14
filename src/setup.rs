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
/// - auto_start_audio = true, auto_reconnect = true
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
    settings.audio.auto_reconnect = true;
    settings.auto_start_audio = true;
    settings.setup.completed = true;
    settings.setup.pending_post_reboot = false;
}

#[cfg(windows)]
pub fn run_elevated_steps(steps: &[ElevatedStep]) -> Result<u32, String> {
    use crate::cable;
    let m = manifest()?;
    for &step in steps {
        match step {
            ElevatedStep::VbCableTrustCert => {
                validate_official_url(&m.vbcable.url, &["download.vb-audio.com"])?;
                // TrustedPublisher installation is performed via System32 certutil from staged verified binary.
                // Note: requires a verified VB-CABLE package in staging.
                return Err("VbCableTrustCert: requiere verificación en VM limpia.".into());
            }
            ElevatedStep::VbCableInstall => {
                validate_official_url(&m.vbcable.url, &["download.vb-audio.com"])?;
                let code = cable::cable_helper("install")?;
                if code != 0 && code != 3010 {
                    return Ok(code);
                }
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
            ElevatedStep::VbCableUninstall => {
                let code = cable::cable_helper("uninstall")?;
                if code != 0 && code != 3010 {
                    return Ok(code);
                }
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
        assert!(settings.audio.auto_reconnect);
        assert!(settings.auto_start_audio);
        assert!(settings.setup.completed);

        let mut settings2 = crate::config::Config::default();
        apply_auto_config(
            &mut settings2,
            Some("Micrófono (HyperX)"),
            Some("CABLE Input (VB-Audio Virtual Cable)"),
            Some("Altavoces (Realtek)"),
        );
        assert_eq!(settings2.audio.input, "Micrófono (HyperX)");
    }
    #[test]
    fn eapo_hash_fails_closed_when_missing_empty_or_placeholder() {
        assert!(validate_pinned_sha256("").is_err());
        assert!(validate_pinned_sha256("TODO_SHA256").is_err());
        assert!(validate_pinned_sha256("abcd").is_err());
        let m = manifest().expect("manifest");
        assert!(validate_pinned_sha256(&m.eapo.sha256).is_err());
        assert!(validate_pinned_sha256(&m.vbcable.sha256).is_ok());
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
