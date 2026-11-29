from pathlib import Path

p = Path(r"C:\mfbuild\src\cable\install.rs")
t = p.read_text(encoding="utf-8")
# guard de limpieza
anchor = "pub fn install_with_status(status: impl Fn(&'static str)) -> Result<(), String> {\n"
guard = """struct TempGuard(PathBuf);
impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn persist_setup(setup: &Path) -> Result<PathBuf, String> {
    let Some(dir) = config_dir() else { return Err("Falta %APPDATA%".into()) };
    let target_dir = dir.join("installer");
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
    let target = target_dir.join("VBCABLE_Setup_x64.exe");
    fs::copy(setup, &target).map_err(|e| format!("No se pudo guardar el instalador: {e}"))?;
    Ok(target)
}

"""
assert anchor in t
t = t.replace(anchor, guard + anchor, 1)
t = t.replace("    restrict_directory(&dir)?;\n",
              "    let _cleanup = TempGuard(dir.clone());\n    restrict_directory(&dir)?;\n", 1)
t = t.replace("    if !package.pinned {\n        note_new_hash(&package, &setup);\n    }\n    remember_setup(&setup);\n",
              "    if !package.pinned {\n        status(\"Versión nueva: SHA-256 distinto; firma VB-Audio verificada.\");\n        note_new_hash(&package, &setup);\n    }\n    let setup = persist_setup(&setup)?;\n    remember_setup(&setup);\n", 1)
t = t.replace("    let setup_wide = wide(&setup);", "    let setup_wide = wide(&setup);", 1)
t = t.replace("    if first != 0 && first != 3010 {\n",
              "    if first == 3010 {\n        set_run_once()?;\n    }\n    if first != 0 && first != 3010 {\n", 1)
p.write_text(t, encoding="utf-8")

# descarga: comprobar curl, timeouts y máximo 2 reintentos
p = Path(r"C:\mfbuild\src\cable\download.rs")
t = p.read_text(encoding="utf-8")
t = t.replace('let curl = system_tool("curl.exe");',
              'let curl = system_tool("curl.exe");\n    if !curl.is_file() {\n        return Err("curl.exe no disponible (requiere Windows 10 1803+). Descarga VB-CABLE desde vb-audio.com/Cable.".into());\n    }', 1)
t = t.replace('&["-L", "--fail", "--retry", "3", "-o", zip_path.to_str().unwrap_or_default(), DIRECT]',
              '&["-L", "--fail", "--retry", "2", "--connect-timeout", "10", "--max-time", "120", "-o", zip_path.to_str().unwrap_or_default(), DIRECT]', 1)
t = t.replace('&["-L", "--fail", "--retry", "3", "-o", page_path.to_str().unwrap_or_default(), PAGE]',
              '&["-L", "--fail", "--retry", "2", "--connect-timeout", "10", "--max-time", "120", "-o", page_path.to_str().unwrap_or_default(), PAGE]', 1)
t = t.replace('&["-L", "--fail", "--retry", "3", "-o", zip_path.to_str().unwrap_or_default(), &url]',
              '&["-L", "--fail", "--retry", "2", "--connect-timeout", "10", "--max-time", "120", "-o", zip_path.to_str().unwrap_or_default(), &url]', 1)
p.write_text(t, encoding="utf-8")
print("phase4 ok")
