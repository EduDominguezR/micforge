use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

pub const PACK45_SHA256: &str = "b950e39f01af1d04ea623c8f6d8eb9b6ea5c477c637295fabf20631c85116bfb";
const DIRECT: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip";
const PAGE: &str = "https://vb-audio.com/Cable/";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_PACKAGE_BYTES: u64 = 32 * 1024 * 1024;

struct TempDir(PathBuf);

impl TempDir {
    fn create() -> Result<Self, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("micforge-vbcable-{}-{stamp}", std::process::id()));
        fs::create_dir(&dir).map_err(|e| format!("Carpeta temporal: {e}"))?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct FetchedPackage {
    pub path: PathBuf,
    _temp: Option<TempDir>,
}

pub struct Package {
    pub path: PathBuf,
    pub hash: [u8; 32],
    pub name: String,
}

pub(super) fn system_tool(name: &str) -> Result<PathBuf, String> {
    use std::os::windows::ffi::OsStringExt;
    let mut buffer = [0u16; 260];
    let len = unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buffer))
    } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("No se pudo localizar System32.".into());
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len])).join(name);
    if !path.is_absolute() {
        return Err("La ruta de la herramienta no es absoluta.".into());
    }
    Ok(path)
}

pub(super) fn stage_package(directory: &Path) -> Result<PathBuf, String> {
    let destination = directory.join("package.zip");
    if let Some(local) = vendor_package() {
        use std::io::Read;
        let mut input = fs::File::open(local)
            .map_err(|e| format!("No se pudo abrir el ZIP local: {e}"))?
            .take(MAX_PACKAGE_BYTES + 1);
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination)
            .map_err(|e| e.to_string())?;
        let bytes = std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
        if bytes > MAX_PACKAGE_BYTES {
            return Err("El paquete de VB-CABLE supera el tamaño permitido.".into());
        }
    } else {
        let status = Command::new(system_tool("curl.exe")?)
            .env_clear()
            .current_dir(directory)
            .args([
                "-q",
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--max-filesize",
                "33554432",
                "--retry",
                "3",
                "--connect-timeout",
                "10",
                "--max-time",
                "90",
                "--output",
            ])
            .arg(&destination)
            .arg(DIRECT)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("No se pudo ejecutar curl.exe: {e}"))?;
        if !status.success() {
            return Err(format!(
                "No se pudo descargar el paquete oficial: {status}."
            ));
        }
    }
    verify_hash(&destination)?;
    Ok(destination)
}

fn decode_hex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (i, chunk) in bytes.chunks(2).enumerate() {
        out[i] = nibble(chunk[0])? << 4 | nibble(chunk[1])?;
    }
    Some(out)
}

fn vendor_package() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    vendor_candidates(exe.parent()?)
        .into_iter()
        .find(|path| path.is_file())
}

fn vendor_candidates(exe_dir: &Path) -> [PathBuf; 2] {
    const NAME: &str = "VBCABLE_Driver_Pack45.zip";
    [
        exe_dir.join(NAME),
        exe_dir.join("vendor").join("vbcable").join(NAME),
    ]
}

fn run_tool(tool: PathBuf, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new(tool)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar la herramienta del sistema: {e}"))
}

fn find_link(page: &str) -> Option<String> {
    const MARK: &str = "VBCABLE_Driver_Pack";
    let mut from = 0;
    while let Some(relative) = page[from..].find(MARK) {
        let start = from + relative;
        let rest = &page[start..];
        let digits = rest[MARK.len()..]
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let end = MARK.len() + digits;
        if digits > 0 && rest[end..].starts_with(".zip") {
            return Some(rest[..end + 4].to_string());
        }
        from = start + MARK.len();
    }
    None
}

/// Devuelve el ZIP local (vendor) o lo descarga a %TEMP% sin elevación.
pub fn fetch_package() -> Result<FetchedPackage, String> {
    if let Some(path) = vendor_package() {
        return Ok(FetchedPackage { path, _temp: None });
    }
    let temp = TempDir::create()?;
    let dir = &temp.0;
    let zip_path = dir.join("VBCABLE_Driver_Pack.zip");
    let curl = system_tool("curl.exe")?;
    if !curl.is_file() {
        return Err("curl.exe no disponible (requiere Windows 10 1803+). Descarga VB-CABLE desde vb-audio.com/Cable.".into());
    }
    let out = run_tool(
        curl.clone(),
        &[
            "-q",
            "-L",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--max-filesize",
            "33554432",
            "--connect-timeout",
            "10",
            "--max-time",
            "90",
            "--fail",
            "--retry",
            "3",
            "-o",
            path_arg(&zip_path)?,
            DIRECT,
        ],
    )?;
    if !out.status.success() {
        let body = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let page_path = dir.join("cable.html");
        let page_out = run_tool(
            curl,
            &[
                "-q",
                "-L",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--max-filesize",
                "33554432",
                "--connect-timeout",
                "10",
                "--max-time",
                "90",
                "--fail",
                "--retry",
                "3",
                "-o",
                path_arg(&page_path)?,
                PAGE,
            ],
        )?;
        if !page_out.status.success() {
            return Err(format!(
                "No se pudo descargar VB-CABLE ({}). {}",
                out.status,
                body.trim()
            ));
        }
        let page = fs::read_to_string(&page_path).unwrap_or_default();
        let name = find_link(&page)
            .ok_or_else(|| "No se encontró el enlace del paquete en vb-audio.com".to_string())?;
        let url = format!("{PAGE}{name}");
        let retry = run_tool(
            system_tool("curl.exe")?,
            &[
                "-q",
                "-L",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--max-filesize",
                "33554432",
                "--connect-timeout",
                "10",
                "--max-time",
                "90",
                "--fail",
                "--retry",
                "3",
                "-o",
                path_arg(&zip_path)?,
                &url,
            ],
        )?;
        if !retry.status.success() {
            return Err(format!("No se pudo descargar {url}"));
        }
    }
    Ok(FetchedPackage {
        path: zip_path,
        _temp: Some(temp),
    })
}

pub fn verify_hash(path: &Path) -> Result<Package, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_PACKAGE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("No se pudo leer el paquete: {e}"))?;
    if bytes.len() as u64 > MAX_PACKAGE_BYTES {
        return Err("El paquete de VB-CABLE supera el tamaño permitido.".into());
    }
    let mut actual = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &bytes, &mut actual) };
    if status.0 < 0 {
        return Err("No se pudo calcular el SHA-256 del paquete".into());
    }
    require_pinned(actual)?;
    Ok(Package {
        path: path.to_path_buf(),
        hash: actual,
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
    })
}

fn require_pinned(actual: [u8; 32]) -> Result<(), String> {
    if decode_hex(PACK45_SHA256) != Some(actual) {
        return Err("El SHA-256 de VB-CABLE no coincide con el paquete admitido. Consulta https://vb-audio.com/Cable/.".into());
    }
    Ok(())
}

fn path_arg(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "La ruta del paquete no es UTF-8.".into())
}

pub fn extract(zip: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| format!("Carpeta de extracción: {e}"))?;
    let out = run_tool(
        system_tool("tar.exe")?,
        &["-xf", path_arg(zip)?, "-C", path_arg(destination)?],
    )?;
    if !out.status.success() {
        return Err(format!(
            "tar.exe no pudo extraer el paquete: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// --selftest-cable: detección + descarga + SHA-256 + extracción, SIN instalar.
pub fn selftest() -> bool {
    println!("MicForge --selftest-cable");
    let mut ok = true;
    match crate::cable::detect().state {
        super::CableState::Ready => println!("[OK] Detección: CABLE Input activo"),
        super::CableState::DisabledOrHidden => println!("[OK] Detección: cable sin salida activa"),
        super::CableState::Missing => println!("[OK] Detección: cable no encontrado"),
        super::CableState::Unknown(e) => {
            println!("[FALLO] Detección: {e}");
            ok = false;
        }
    }
    let package = match fetch_package() {
        Ok(p) => {
            println!("[OK] Descarga: {}", p.path.display());
            p
        }
        Err(e) => {
            println!("[FALLO] Descarga: {e}");
            return false;
        }
    };
    let verified = match verify_hash(&package.path) {
        Ok(p) => {
            println!("[OK] SHA-256: {}", p.name);
            println!(
                "       {}",
                p.hash
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            p
        }
        Err(e) => {
            println!("[FALLO] SHA-256: {e}");
            return false;
        }
    };
    let temp = match TempDir::create() {
        Ok(temp) => temp,
        Err(error) => {
            println!("[FALLO] {error}");
            return false;
        }
    };
    let dir = temp.0.join("extraido");
    match extract(&verified.path, &dir) {
        Ok(()) => {
            let setup = dir.join("VBCABLE_Setup_x64.exe");
            println!(
                "[{}] Extracción: {}",
                if setup.is_file() { "OK" } else { "FALLO" },
                setup.display()
            );
            ok &= setup.is_file();
        }
        Err(e) => {
            println!("[FALLO] Extracción: {e}");
            ok = false;
        }
    }
    println!(
        "{}",
        if ok {
            "RESULTADO: OK"
        } else {
            "RESULTADO: FALLO"
        }
    );
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_digest() {
        assert!(require_pinned(decode_hex(PACK45_SHA256).unwrap()).is_ok());
        assert!(require_pinned([0; 32]).is_err());
    }

    #[test]
    fn skips_invalid_package_names() {
        assert_eq!(
            find_link("VBCABLE_Driver_Pack99/else.zip VBCABLE_Driver_Pack45.zip"),
            Some("VBCABLE_Driver_Pack45.zip".into())
        );
        assert_eq!(find_link("VBCABLE_Driver_Pack45%2f.zip"), None);
    }
}
