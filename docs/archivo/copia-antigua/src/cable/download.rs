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

pub struct Package {
    pub path: PathBuf,
    pub hash: [u8; 32],
    pub pinned: bool,
    pub name: String,
}

fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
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
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            roots.push(dir.join("vendor").join("vbcable"));
        }
    }
    if let Ok(dir) = std::env::current_dir() {
        roots.push(dir.clone());
        roots.push(dir.join("vendor").join("vbcable"));
    }
    let mut found: Option<(u32, PathBuf)> = None;
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("VBCABLE_Driver_Pack")
                || !name.to_ascii_lowercase().ends_with(".zip")
            {
                continue;
            }
            let digits: String = name.chars().filter(|c| c.is_ascii_digit()).collect();
            let version = digits.parse::<u32>().unwrap_or(0);
            if found.as_ref().is_none_or(|(v, _)| version >= *v) {
                found = Some((version, entry.path()));
            }
        }
    }
    found.map(|(_, path)| path)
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
        if digits > 0 {
            let end = rest.find(".zip").map(|p| p + 4)?;
            let candidate = &rest[..end];
            if candidate
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
            {
                return Some(candidate.to_string());
            }
        }
        from = start + MARK.len();
    }
    None
}

/// Devuelve el ZIP local (vendor) o lo descarga a %TEMP% sin elevación.
pub fn fetch_package() -> Result<PathBuf, String> {
    if let Some(path) = vendor_package() {
        return Ok(path);
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dir = std::env::temp_dir().join(format!("micforge-vbcable-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("Carpeta temporal: {e}"))?;
    let zip_path = dir.join("VBCABLE_Driver_Pack.zip");
    let curl = system_tool("curl.exe");
    if !curl.is_file() {
        return Err("curl.exe no disponible (requiere Windows 10 1803+). Descarga VB-CABLE desde vb-audio.com/Cable.".into());
    }
    let out = run_tool(
        curl.clone(),
        &[
            "-L",
            "--fail",
            "--retry",
            "3",
            "-o",
            zip_path.to_str().unwrap_or_default(),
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
                "-L",
                "--fail",
                "--retry",
                "3",
                "-o",
                page_path.to_str().unwrap_or_default(),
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
            system_tool("curl.exe"),
            &[
                "-L",
                "--fail",
                "--retry",
                "3",
                "-o",
                zip_path.to_str().unwrap_or_default(),
                &url,
            ],
        )?;
        if !retry.status.success() {
            return Err(format!("No se pudo descargar {url}"));
        }
    }
    Ok(zip_path)
}

pub fn verify_hash(path: &Path) -> Result<Package, String> {
    let bytes = fs::read(path).map_err(|e| format!("No se pudo leer el paquete: {e}"))?;
    let mut actual = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &bytes, &mut actual) };
    if status.0 < 0 {
        return Err("No se pudo calcular el SHA-256 del paquete".into());
    }
    let pinned = decode_hex(PACK45_SHA256) == Some(actual);
    Ok(Package {
        path: path.to_path_buf(),
        hash: actual,
        pinned,
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
    })
}

pub fn extract(zip: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|e| format!("Carpeta de extracción: {e}"))?;
    let out = run_tool(
        system_tool("tar.exe"),
        &[
            "-xf",
            zip.to_str().unwrap_or_default(),
            "-C",
            destination.to_str().unwrap_or_default(),
        ],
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
    match crate::cable::installed() {
        Ok(true) => println!("[OK] Detección: CABLE Input y CABLE Output presentes"),
        Ok(false) => {
            println!("[OK] Detección: dispositivos aún no presentes (normal antes de instalar)")
        }
        Err(e) => {
            println!("[FALLO] Detección: {e}");
            ok = false;
        }
    }
    let package = match fetch_package() {
        Ok(p) => {
            println!("[OK] Descarga: {}", p.display());
            p
        }
        Err(e) => {
            println!("[FALLO] Descarga: {e}");
            return false;
        }
    };
    let verified = match verify_hash(&package) {
        Ok(p) => {
            println!(
                "[{}] SHA-256: {}",
                if p.pinned { "OK" } else { "FALLO" },
                p.name
            );
            println!(
                "       {}",
                p.hash
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            if !p.pinned {
                ok = false;
            }
            p
        }
        Err(e) => {
            println!("[FALLO] SHA-256: {e}");
            return false;
        }
    };
    let dir = std::env::temp_dir().join(format!("micforge-selftest-{}", std::process::id()));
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
