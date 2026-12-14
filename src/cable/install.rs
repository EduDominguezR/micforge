use std::{
    fs, io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, LocalFree, HLOCAL, HWND},
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
            Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE},
            GetTokenInformation, TokenElevation,
            WinTrust::*,
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY,
        },
        Storage::FileSystem::CreateDirectoryW,
        System::{
            Com::{CoCreateGuid, CoTaskMemFree},
            Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
            Threading::{
                GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject,
                INFINITE,
            },
        },
        UI::{
            Shell::{
                FOLDERID_ProgramData, SHGetKnownFolderPath, ShellExecuteExW, KF_FLAG_DEFAULT,
                SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            },
            WindowsAndMessaging::SW_HIDE,
        },
    },
};

pub const OFFLINE_SIGNATURE_NOTICE: &str =
    "Revocación sin conexión; firmante y SHA-256 verificados.";
pub const REBOOT_REQUIRED: &str = "REBOOT_REQUIRED";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UAC_CANCELED: u32 = 0x8007_04c7;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn create_protected_directory(path: &Path) -> Result<(), String> {
    let name = wide(path);
    unsafe {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            // OWNER RIGHTS removes the implicit WRITE_DAC of a file owner.
            w!("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;RC;;;OW)"),
            1,
            &mut descriptor,
            None,
        )
        .map_err(|e| e.to_string())?;
        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let result = CreateDirectoryW(PCWSTR(name.as_ptr()), Some(&attrs));
        let _ = LocalFree(HLOCAL(descriptor.0));
        result.map_err(|e| format!("No se pudo crear de forma segura {}: {e}", path.display()))
    }
}

fn verify_signature(executable: PCWSTR) -> Result<bool, String> {
    let verify = |revocation: bool| {
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: executable,
            ..Default::default()
        };
        let mut trust = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: if revocation {
                WTD_REVOKE_WHOLECHAIN
            } else {
                WTD_REVOKE_NONE
            },
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: if revocation {
                WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT
            } else {
                WTD_REVOCATION_CHECK_NONE
            },
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        unsafe {
            let result = WinVerifyTrustEx(HWND::default(), &mut action, &mut trust);
            let mut signer_text = String::new();
            if result == 0 {
                let provider = WTHelperProvDataFromStateData(trust.hWVTStateData);
                if !provider.is_null() {
                    let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
                    if !signer.is_null() {
                        let cert = WTHelperGetProvCertFromChain(signer, 0);
                        if let Some(cert) = cert.as_ref() {
                            let mut subject = [0u16; 256];
                            let len = CertGetNameStringW(
                                cert.pCert,
                                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                                0,
                                None,
                                Some(&mut subject),
                            ) as usize;
                            if len > 1 && len <= subject.len() {
                                signer_text = String::from_utf16_lossy(&subject[..len - 1]);
                            }
                        }
                    }
                }
            }
            trust.dwStateAction = WTD_STATEACTION_CLOSE;
            let _ = WinVerifyTrustEx(HWND::default(), &mut action, &mut trust);
            let accepted =
                signer_text.eq_ignore_ascii_case("BUREL VINCENT Entrepreneur individuel");
            (result, accepted, signer_text)
        }
    };
    let (result, accepted, signer) = verify(true);
    let offline = result as u32 == 0x8009_2013;
    let (result, accepted, signer) = if offline {
        verify(false)
    } else {
        (result, accepted, signer)
    };
    if result != 0 {
        return Err(format!(
            "Windows rechazó la firma del instalador (0x{:08X})",
            result as u32
        ));
    }
    if !accepted {
        return Err(format!("Firmante no reconocido: {signer}"));
    }
    Ok(offline)
}

fn run_elevated(setup: &Path, parameters: &str) -> Result<u32, String> {
    let executable = wide(setup);
    let system = super::download::system_tool("shutdown.exe")?;
    let directory = wide(system.parent().ok_or("Falta la ruta de System32.")?);
    let params: Vec<u16> = parameters.encode_utf16().chain(Some(0)).collect();
    let lp_parameters = if parameters.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(params.as_ptr())
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(executable.as_ptr()),
        lpParameters: lp_parameters,
        lpDirectory: PCWSTR(directory.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|error| {
            if error.code().0 as u32 == UAC_CANCELED {
                "Cancelaste la solicitud de administrador (UAC). Pulsa Reintentar para volver a intentarlo.".into()
            } else {
                format!("No se pudo iniciar el instalador de VB-Audio: {error}")
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err("Windows no devolvió el proceso del instalador".into());
        }
        let wait = WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        let result = if wait.0 == 0 {
            GetExitCodeProcess(info.hProcess, &mut code)
                .map(|_| code)
                .map_err(|e| e.to_string())
        } else {
            Err(io::Error::last_os_error().to_string())
        };
        let _ = CloseHandle(info.hProcess);
        result
    }
}

fn wait_for_devices() -> bool {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if crate::cable::detect().state == super::CableState::Ready {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

pub fn set_run_once() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let command = reboot_command(&exe);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
            w!("MicForge"),
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            (command.len() * 2) as u32,
        )
        .ok()
        .map_err(|e| format!("No se pudo programar el reinicio: {e}"))
    }
}

fn reboot_command(exe: &Path) -> Vec<u16> {
    let mut command: Vec<u16> = vec![u16::from(b'"')];
    command.extend(exe.as_os_str().encode_wide());
    command.extend("\" --post-reboot".encode_utf16().chain(Some(0)));
    command
}

pub fn post_reboot_recovery() -> bool {
    let _ = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
            w!("MicForge"),
        )
    };
    wait_for_devices()
}

pub fn reboot_now() -> Result<(), String> {
    let shutdown = super::download::system_tool("shutdown.exe")?;
    set_run_once()?;
    let result = Command::new(shutdown)
        .args(["/r", "/t", "10"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo reiniciar: {e}"));
    result.map(|_| ())
}

struct TempGuard(PathBuf);
impl Drop for TempGuard {
    fn drop(&mut self) {
        for _ in 0..3 {
            match fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }
}

pub fn install_with_status(status: impl Fn(&'static str)) -> Result<(), String> {
    if !crate::cable::CABLE_INSTALL_ENABLED {
        return Err(crate::cable::MANUAL_SETUP.into());
    }
    status("Detectando dispositivos de audio…");
    match crate::cable::detect().state {
        super::CableState::Ready => return Ok(()),
        super::CableState::Missing => {}
        super::CableState::DisabledOrHidden => {
            return Err("El cable está instalado pero desactivado en Sonido".into())
        }
        super::CableState::Unknown(error) => return Err(error),
    }
    status("Esperando al instalador oficial de VB-Audio…");
    let first = launch_helper("install")?;
    status("Esperando dispositivos…");
    if wait_for_devices() {
        return Ok(());
    }
    if first == 3010 {
        set_run_once()?;
        return Err(format!(
            "{REBOOT_REQUIRED}:reinicia Windows para completar la instalación del cable"
        ));
    }
    Err("El instalador terminó sin que aparezcan CABLE Input y CABLE Output. Pulsa Actualizar o consulta la guía oficial.".into())
}

pub fn uninstall() -> Result<(), String> {
    if !crate::cable::CABLE_INSTALL_ENABLED {
        return Err(crate::cable::MANUAL_SETUP.into());
    }
    launch_helper("uninstall").map(|_| ())
}

fn launch_helper(action: &str) -> Result<u32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let code = run_elevated(&exe, &format!("--cable-helper {action}"))?;
    match code {
        0 | 3010 => Ok(code),
        code => Err(format!(
            "El auxiliar de VB-CABLE terminó con código {code}."
        )),
    }
}

fn program_data() -> Result<PathBuf, String> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None)
            .map_err(|e| e.to_string())?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        if !path.is_absolute() {
            return Err("La ruta ProgramData no es absoluta.".into());
        }
        Ok(path)
    }
}

fn token_elevated() -> Result<bool, String> {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|e| e.to_string())?;
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0;
        let result = GetTokenInformation(
            token,
            TokenElevation,
            Some(std::ptr::from_mut(&mut info).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        let _ = CloseHandle(token);
        result.map_err(|e| e.to_string())?;
        Ok(info.TokenIsElevated != 0)
    }
}

fn require_elevated(elevated: bool) -> Result<(), String> {
    if elevated {
        Ok(())
    } else {
        Err("El auxiliar necesita un token elevado.".into())
    }
}

fn valid_archive_entry(name: &str) -> bool {
    let name = name.strip_suffix('/').unwrap_or(name);
    !name.is_empty()
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._- ()".contains(&b))
                && !matches!(
                    part.split('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                )
        })
}

fn package_setup(directory: &Path) -> Result<PathBuf, String> {
    let mut directories = vec![directory.to_path_buf()];
    let mut setup = None;
    while let Some(dir) = directories.pop() {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            use std::os::windows::fs::MetadataExt;
            let entry = entry.map_err(|e| e.to_string())?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err("El paquete contiene un punto de reanálisis.".into());
            }
            if metadata.is_dir() {
                directories.push(entry.path());
            } else if metadata.is_file()
                && entry
                    .file_name()
                    .eq_ignore_ascii_case("VBCABLE_Setup_x64.exe")
                && setup.replace(entry.path()).is_some()
            {
                return Err("El paquete contiene más de un instalador x64.".into());
            }
        }
    }
    let setup = setup.ok_or("Paquete incompleto: falta VBCABLE_Setup_x64.exe.")?;
    let parent = setup
        .parent()
        .ok_or("El instalador no tiene carpeta de trabajo.")?;
    for extension in ["inf", "cat", "sys"] {
        let has_file = fs::read_dir(parent)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .any(|entry| {
                entry.file_type().is_ok_and(|kind| kind.is_file())
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
            });
        if !has_file {
            return Err(format!(
                "Paquete incompleto: falta un archivo .{extension} junto al instalador."
            ));
        }
    }
    Ok(setup)
}

fn installer_command(setup: &Path, action: &str) -> Result<Command, String> {
    if !setup.is_absolute() {
        return Err("La ruta del instalador no es absoluta.".into());
    }
    let parent = setup
        .parent()
        .ok_or("El instalador no tiene carpeta de trabajo.")?;
    let mut command = Command::new(setup);
    command.current_dir(parent).arg(action);
    Ok(command)
}

fn with_staging<T>(
    guard: TempGuard,
    work: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    work(&guard.0)
}

pub fn cable_helper(action: &str) -> Result<u32, String> {
    require_elevated(token_elevated()?)?;
    let switch = match action {
        "install" => "-i",
        "uninstall" => "-u",
        _ => return Err("Acción de VB-CABLE no válida.".into()),
    };
    if !crate::cable::CABLE_INSTALL_ENABLED {
        return Err(crate::cable::MANUAL_SETUP.into());
    }
    let root = program_data()?.join("MicForge");
    // No reutilizar un padre preexistente: también podría ser un junction.
    create_protected_directory(&root)?;
    with_staging(TempGuard(root), |root| run_staged(root, switch))
}

fn run_staged(root: &Path, switch: &str) -> Result<u32, String> {
    let id = unsafe { CoCreateGuid() }.map_err(|e| e.to_string())?;
    let staging = root.join(format!("staging-{:032x}", id.to_u128()));
    create_protected_directory(&staging)?;
    let zip = super::download::stage_package(&staging)?;
    let extraction = staging.join("package");
    create_protected_directory(&extraction)?;
    let tar = super::download::system_tool("tar.exe")?;
    let list = Command::new(&tar)
        .env_clear()
        .current_dir(&staging)
        .arg("-tf")
        .arg(&zip)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let entries = std::str::from_utf8(&list.stdout).map_err(|e| e.to_string())?;
    if !list.status.success() || entries.is_empty() || !entries.lines().all(valid_archive_entry) {
        return Err("El ZIP contiene rutas no admitidas o no se pudo listar.".into());
    }
    let types = Command::new(&tar)
        .env_clear()
        .current_dir(&staging)
        .arg("-tvf")
        .arg(&zip)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let types_text = std::str::from_utf8(&types.stdout).map_err(|e| e.to_string())?;
    if !types.status.success()
        || types_text.lines().count() != entries.lines().count()
        || !types_text.lines().all(|line| line.starts_with(['-', 'd']))
    {
        return Err("El ZIP contiene enlaces o entradas que no son archivos ni carpetas.".into());
    }
    let extracted = Command::new(&tar)
        .env_clear()
        .current_dir(&staging)
        .args(["--no-same-owner", "--no-same-permissions", "-xf"])
        .arg(&zip)
        .arg("-C")
        .arg(&extraction)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !extracted.status.success() {
        return Err(format!(
            "No se pudo extraer el ZIP: {}",
            String::from_utf8_lossy(&extracted.stderr).trim()
        ));
    }
    let setup = package_setup(&extraction)?;
    let mut command = installer_command(&setup, switch)?;
    let setup_wide = wide(&setup);
    if verify_signature(PCWSTR(setup_wide.as_ptr()))? {
        eprintln!("{OFFLINE_SIGNATURE_NOTICE}");
    }
    let status = command
        .status()
        .map_err(|e| format!("No se pudo iniciar el instalador oficial: {e}"))?;
    Ok(status.code().unwrap_or(1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> TempGuard {
        let id = unsafe { CoCreateGuid() }.unwrap();
        let path = std::env::temp_dir().join(format!("micforge-helper-test-{:032x}", id.to_u128()));
        fs::create_dir(&path).unwrap();
        TempGuard(path)
    }

    #[test]
    fn rejects_zip_slip_and_windows_device_paths() {
        for name in [
            "../setup.exe",
            "folder/../setup.exe",
            "/absolute",
            r"C:\file",
            "a:b",
            "NUL.exe",
            "folder./x",
            "foo//bar",
        ] {
            assert!(!valid_archive_entry(name), "{name}");
        }
        assert!(valid_archive_entry("Pack45/VBCABLE_Setup_x64.exe"));
    }

    #[test]
    fn requires_driver_files_in_the_installers_directory() {
        let temp = fixture();
        let dir = temp.0.join("Pack45");
        fs::create_dir(&dir).unwrap();
        let setup = dir.join("VBCABLE_Setup_x64.exe");
        fs::write(&setup, []).unwrap();
        for extension in ["inf", "cat", "sys"] {
            assert!(package_setup(&temp.0)
                .unwrap_err()
                .contains(&format!(".{extension}")));
            fs::write(dir.join(format!("driver.{extension}")), []).unwrap();
        }
        assert_eq!(package_setup(&temp.0).unwrap(), setup);
        let command = installer_command(&setup, "-i").unwrap();
        assert_eq!(command.get_current_dir(), Some(dir.as_path()));
    }

    #[test]
    fn cleanup_waits_for_runner_to_return() {
        let temp = fixture();
        let path = temp.0.clone();
        with_staging(temp, |staging| {
            assert!(staging.is_dir());
            std::thread::scope(|scope| {
                scope.spawn(|| assert!(staging.is_dir())).join().unwrap();
            });
            assert!(staging.is_dir());
            Ok(())
        })
        .unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn rejects_an_unelevated_token() {
        assert!(require_elevated(false).is_err());
        assert!(require_elevated(true).is_ok());
    }

    #[test]
    fn run_once_keeps_post_reboot_argument_before_the_terminator() {
        let command = reboot_command(Path::new(r"C:\Program Files\MicForge\MicForge.exe"));
        let (last, text) = command.split_last().unwrap();
        assert_eq!(*last, 0);
        assert!(!text.contains(&0));
        assert_eq!(
            String::from_utf16(text).unwrap(),
            "\"C:\\Program Files\\MicForge\\MicForge.exe\" --post-reboot"
        );
    }
}
