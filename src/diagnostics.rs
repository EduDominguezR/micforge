use std::{
    backtrace::Backtrace,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

static EXITING: AtomicBool = AtomicBool::new(false);

pub fn mark_exiting() {
    EXITING.store(true, Relaxed);
}

pub fn is_exiting() -> bool {
    EXITING.load(Relaxed)
}

pub fn install_panic_hook(path: PathBuf, config_path: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        crate::music::recover_logged(&config_path);
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| "ubicación desconocida".into());
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic sin mensaje".into());
        let report = format!(
            "MicForge se cerró por un error.\n\n{message}\n\n{location}\n\nRegistro:\n{}\n\n{}",
            path.display(),
            Backtrace::force_capture()
        );
        let _ = fs::write(&path, &report);
        if is_exiting() {
            log_static(&format!(
                "Panic durante el cierre (sin cuadro modal): {message} @ {location}"
            ));
            return;
        }
        #[cfg(windows)]
        alert(&format!(
            "MicForge se cerró por un error.\n\n{message}\n\n{location}\n\nRegistro:\n{}",
            path.display()
        ));
        #[cfg(not(windows))]
        eprintln!("{report}");
    }));
}

pub fn log(config: &Path, message: &str) {
    let path = config.with_file_name("micforge.log");
    log_to_path(&path, message);
}

/// Registra un mensaje sin necesitar la ruta de config (usa APPDATA o temp).
/// Útil desde contextos sin acceso al Path de State (p.ej. Drop de DspWorker).
pub fn log_static(message: &str) {
    let path = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MicForge")
        .join("micforge.log");
    log_to_path(&path, message);
}

fn log_to_path(path: &Path, message: &str) {
    if path
        .metadata()
        .is_ok_and(|metadata| metadata.len() >= 256 * 1024)
    {
        let rotated = path.with_extension("log.1");
        if fs::rename(path, rotated).is_err() {
            return;
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let _ = writeln!(file, "{timestamp} {message}");
    }
}

/// --selftest-cable necesita stdout aunque el exe sea windows_subsystem=windows.
#[cfg(windows)]
pub fn attach_console() {
    use windows::Win32::System::Console::{AllocConsole, AttachConsole};
    unsafe {
        if AttachConsole(u32::MAX).is_err() {
            let _ = AllocConsole();
        }
    }
}

#[cfg(not(windows))]
pub fn attach_console() {}

#[cfg(windows)]
pub fn alert(message: &str) {
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    };
    let message: Vec<_> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            w!("MicForge"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(windows)]
pub struct Instance(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Instance {
    pub fn acquire() -> windows::core::Result<Option<Self>> {
        use windows::{
            core::w,
            Win32::{
                Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
                System::Threading::CreateMutexW,
            },
        };
        unsafe {
            let handle = CreateMutexW(None, false, w!("Local\\MicForge.AudioProcessor"))?;
            let already_exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let instance = Self(handle);
            Ok((!already_exists).then_some(instance))
        }
    }
}

#[cfg(windows)]
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    if crate::isolated() {
        return Ok(());
    }
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::w,
        Win32::{
            Foundation::ERROR_FILE_NOT_FOUND,
            System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
        },
    };
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("MicForge");
    if enabled {
        let exe = std::env::current_exe()?;
        let mut command = vec![u16::from(b'"')];
        command.extend(exe.as_os_str().encode_wide());
        command.extend("\" --autostart".encode_utf16().chain(Some(0)));
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                (command.len() * 2) as u32,
            )
        }
        .ok()?;
    } else {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) };
        if result != ERROR_FILE_NOT_FOUND {
            result.ok()?;
        }
    }
    Ok(())
}
