use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const HEADER: &str = "# MicForge Music EQ (gestionado por MicForge; no editar)\r\n";
pub const INCLUDE: &str = "Include: micforge_music.txt";
pub const GUIDE: &str = "https://sourceforge.net/p/equalizerapo/wiki/Documentation/";
pub const HZ: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
pub const PROFILES: [(&str, [f32; 10]); 6] = [
    ("Plano", [0.; 10]),
    (
        "Graves reforzados",
        [6., 6., 4., 2., 0., 0., 0., 0., 0., 0.],
    ),
    (
        "Música equilibrada",
        [2., 2., 1., 0., -1., -1., 0., 1., 2., 2.],
    ),
    ("Vocales", [-2., -2., -1., 0., 2., 3., 3., 2., 0., -1.]),
    ("Rock", [5., 4., 2., 0., -2., -1., 2., 4., 5., 5.]),
    ("Electrónica", [6., 5., 2., 0., -2., 0., 1., 3., 5., 6.]),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Music {
    pub active: bool,
    pub device: String,
    pub device_command: String,
    pub gain: [f32; 10],
    pub enabled: [bool; 10],
    pub automatic: bool,
    pub follow_default: bool,
    pub preamp: f32,
    pub profile: usize,
    pub pending_restore: bool,
    pub restore_dir: Option<PathBuf>,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            active: false,
            device: String::new(),
            device_command: String::new(),
            gain: [0.; 10],
            enabled: [true; 10],
            automatic: true,
            follow_default: true,
            preamp: 0.,
            profile: 0,
            pending_restore: false,
            restore_dir: None,
        }
    }
}

fn bounded(value: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() {
        (value.clamp(low, high) * 10.).round() / 10. + 0.
    } else {
        0.
    }
}

impl Music {
    pub fn sanitize(&mut self) {
        self.gain = self.gain.map(|g| bounded(g, -12., 12.));
        self.preamp = bounded(self.preamp, -24., 0.);
        self.profile = self.profile.min(PROFILES.len());
    }

    pub fn attenuation(&self) -> f32 {
        if !self.automatic {
            return bounded(self.preamp, -24., 0.);
        }
        let gains = self.gain.map(|g| f64::from(bounded(g, -12., 12.)));
        if !gains
            .iter()
            .zip(self.enabled)
            .any(|(&db, enabled)| enabled && db > 0.)
        {
            return 0.;
        }
        let mut peak: f64 = 0.;
        for rate in [44100., 48000., 96000., 192000.] {
            let nyquist = rate / 2.;
            let filters = HZ
                .map(f64::from)
                .into_iter()
                .zip(gains)
                .zip(self.enabled)
                .enumerate()
                .filter(|(_, ((_, gain), on))| *on && *gain != 0.)
                .map(|(i, ((hz, gain), _))| biquad(i, hz, gain, rate))
                .collect::<Vec<_>>();
            for hz in std::iter::once(0.)
                .chain((0..=1024).map(|i| 10. * (nyquist / 10.).powf(i as f64 / 1024.)))
                .chain(HZ.map(f64::from))
            {
                let w = std::f64::consts::TAU * hz / rate;
                let (s, c) = w.sin_cos();
                let (s2, c2) = (2. * w).sin_cos();
                let power =
                    |[a, b, d]: [f64; 3]| (a + b * c + d * c2).powi(2) + (b * s + d * s2).powi(2);
                let total: f64 = filters
                    .iter()
                    .map(|&(b, a)| 10. * (power(b) / power(a)).log10())
                    .sum();
                peak = peak.max(total);
            }
        }
        -((peak * 10.).ceil().min(240.) as f32) / 10. + 0.
    }

    pub(crate) fn text(&self, device_ok: bool, test: bool) -> String {
        let mut text = HEADER.to_owned();
        if !(self.active || test) || !device_ok || device_guid(&self.device_command).is_none() {
            return text;
        }
        use std::fmt::Write as _;
        let preamp = if test { -15. } else { self.attenuation() };
        let _ = write!(
            text,
            "{}\r\nPreamp: {preamp:.1} dB\r\n",
            self.device_command
        );
        if !test {
            for (i, hz) in HZ.into_iter().enumerate().filter(|(i, _)| self.enabled[*i]) {
                let (kind, q) = filter(i);
                let gain = bounded(self.gain[i], -12., 12.);
                let _ = write!(
                    text,
                    "Filter {}: ON {kind} Fc {hz} Hz Gain {gain:.1} dB Q {q}\r\n",
                    i + 1
                );
            }
        }
        text
    }
}

fn filter(i: usize) -> (&'static str, f64) {
    match i {
        0 => ("LSC", 0.707),
        9 => ("HSC", 0.707),
        _ => ("PK", 1.4),
    }
}

fn biquad(i: usize, hz: f64, gain: f64, rate: f64) -> ([f64; 3], [f64; 3]) {
    let a = 10_f64.powf(gain / 40.);
    let (sin, cos) = (std::f64::consts::TAU * hz / rate).sin_cos();
    let alpha = sin / (2. * filter(i).1);
    let (p, m, t) = (a + 1., a - 1., 2. * a.sqrt() * alpha);
    match i {
        0 => (
            [
                a * (p - m * cos + t),
                2. * a * (m - p * cos),
                a * (p - m * cos - t),
            ],
            [p + m * cos + t, -2. * (m + p * cos), p + m * cos - t],
        ),
        9 => (
            [
                a * (p + m * cos + t),
                -2. * a * (m + p * cos),
                a * (p + m * cos - t),
            ],
            [p - m * cos + t, 2. * (m - p * cos), p - m * cos - t],
        ),
        _ => (
            [1. + alpha * a, -2. * cos, 1. - alpha * a],
            [1. + alpha / a, -2. * cos, 1. - alpha / a],
        ),
    }
}

pub(crate) fn device_guid(line: &str) -> Option<&str> {
    let pattern = line.strip_prefix("Device:")?;
    if line.len() > 1024
        || line
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '`'))
    {
        return None;
    }
    let mut guids = pattern.split_whitespace().filter(|word| {
        word.len() == 38
            && word.starts_with('{')
            && word.ends_with('}')
            && word.as_bytes()[1..37].iter().enumerate().all(|(i, b)| {
                if [8, 13, 18, 23].contains(&i) {
                    *b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
    });
    let guid = guids.next()?;
    guids.next().is_none().then_some(guid)
}

pub fn valid_device(music: &Music) -> bool {
    let Some(guid) = device_guid(&music.device_command) else {
        return false;
    };
    endpoint(guid).is_some_and(|(desc, connection, active)| {
        active
            && !crate::audio::virtual_endpoint(&format!("{desc} ({connection})"), true)
            && same_device(&music.device, &desc, &connection)
    })
}

/// Equalizer APO solo actúa si su APO hijo está registrado en ese endpoint.
pub fn device_hooked(music: &Music) -> bool {
    device_guid(&music.device_command).is_some_and(hooked)
}

/// Nombre visible del endpoint para un GUID (respaldo del modo hijo
/// `--music-check` cuando no llega el nombre junto al GUID).
#[cfg(windows)]
pub fn device_name_for_guid(guid: &str) -> Option<String> {
    let (desc, connection, _) = endpoint(guid)?;
    Some(if connection.is_empty() {
        desc
    } else {
        format!("{desc} ({connection})")
    })
}

#[cfg(not(windows))]
pub fn device_name_for_guid(_: &str) -> Option<String> {
    None
}

/// Descriptor, nombre de conexión y si el endpoint está activo, según MMDevices.
#[cfg(windows)]
fn endpoint_named(flow: &str, guid: &str) -> Option<(String, String, bool)> {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\{flow}\{guid}");
    let desc = registry_string(
        &format!(r"{key}\Properties"),
        "{a45c254e-df1c-4efd-8020-67d146a850e0},2",
    )?;
    let connection = registry_string(
        &format!(r"{key}\Properties"),
        "{b3f8fa53-0004-438e-9003-51a46e139bfc},6",
    )
    .unwrap_or_default();
    let state = registry_dword(&key, "DeviceState")?;
    Some((desc, connection, state == 1))
}

#[cfg(windows)]
fn endpoint(guid: &str) -> Option<(String, String, bool)> {
    endpoint_named("Render", guid)
}

/// Nombre visible de la primera entrada con el APO de 1.4.2 registrado.
#[cfg(windows)]
pub fn capture_hooked() -> Option<String> {
    subkeys("Capture").into_iter().find_map(|guid| {
        if !hooked(&guid) {
            return None;
        }
        let (desc, connection, _) = endpoint_named("Capture", &guid)?;
        Some(if connection.is_empty() {
            desc
        } else {
            format!("{desc} ({connection})")
        })
    })
}

#[cfg(not(windows))]
pub fn capture_hooked() -> Option<String> {
    None
}

/// ¿Sigue existiendo el endpoint del `Device:` guardado?
#[cfg(windows)]
pub fn device_exists(music: &Music) -> bool {
    device_guid(&music.device_command).is_some_and(|guid| endpoint(guid).is_some())
}

#[cfg(not(windows))]
pub fn device_exists(_: &Music) -> bool {
    false
}

#[cfg(not(windows))]
fn endpoint(_: &str) -> Option<(String, String, bool)> {
    None
}

#[cfg(windows)]
fn hooked(guid: &str) -> bool {
    use windows::{
        core::PCWSTR,
        Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ},
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let key = wide(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{guid}"));
    let mut handle = HKEY::default();
    let result = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            0,
            KEY_READ,
            &mut handle,
        )
    };
    if result.0 == 0 {
        unsafe {
            let _ = RegCloseKey(handle);
        }
        true
    } else {
        false
    }
}

#[cfg(not(windows))]
fn hooked(_: &str) -> bool {
    false
}

/// Compara el nombre visible ("Altavoces (2- Realtek(R) Audio)") con las
/// propiedades del endpoint usando el mismo normalizador que la detección de
/// cable: el prefijo "2- " solo existe en la interfaz.
fn same_device(selected: &str, desc: &str, connection: &str) -> bool {
    let selected = crate::audio::normalize_endpoint(selected);
    if selected == crate::audio::normalize_endpoint(&format!("{desc} ({connection})")) {
        return true;
    }
    !selected.contains('(') && selected == crate::audio::normalize_endpoint(desc)
}

/// Default Windows output plus the Equalizer APO `Device:` line for it.
#[cfg(windows)]
pub fn default_device() -> Option<(String, String)> {
    let name = crate::audio::default_output_name()?;
    let id = crate::cable::default_render_id()?;
    let guid = endpoint_guid(&id)?;
    let (desc, connection, active) = endpoint(guid)?;
    let display = format!("{desc} ({connection})");
    if !active || crate::audio::virtual_endpoint(&display, true) {
        return None;
    }
    (same_device(&name, &desc, &connection)
        || name
            .to_ascii_lowercase()
            .contains(&desc.to_ascii_lowercase()))
    .then(|| (name, format!("Device: {guid}")))
}

#[cfg(not(windows))]
pub fn default_device() -> Option<(String, String)> {
    None
}

/// GUID de endpoint a partir del id de MMDevice ("{0.0.0.00000000}.{guid}").
fn endpoint_guid(id: &str) -> Option<&str> {
    id.rsplit_once('.')
        .map(|(_, guid)| guid.trim())
        .filter(|guid| device_guid(&format!("Device: {guid}")).is_some())
}

/// Sin permiso de escritura no hay integración, pero se puede copiar a mano.
pub fn writable(dir: &Path) -> bool {
    if crate::isolated() {
        return false;
    }
    let probe = dir.join(format!(".micforge-{}.tmp", std::process::id()));
    match OpenOptions::new().create_new(true).write(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(probe);
            true
        }
        Err(error) => error.kind() == io::ErrorKind::AlreadyExists,
    }
}

/// Device automático para una salida concreta (por nombre visible).
#[cfg(windows)]
pub fn device_for(name: &str) -> Option<String> {
    subkeys("Render").into_iter().find_map(|guid| {
        let (desc, connection, active) = endpoint(&guid)?;
        let display = format!("{desc} ({connection})");
        (active
            && !crate::audio::virtual_endpoint(&display, true)
            && same_device(name, &desc, &connection))
        .then(|| format!("Device: {guid}"))
    })
}

#[cfg(not(windows))]
pub fn device_for(_: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn subkeys(flow: &str) -> Vec<String> {
    use windows::{
        core::PWSTR,
        Win32::System::Registry::{
            RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        },
    };
    let mut guids = Vec::new();
    let mut path: Vec<u16> = match flow {
        "Capture" => r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture"
            .encode_utf16()
            .collect(),
        _ => r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render"
            .encode_utf16()
            .collect(),
    };
    path.push(0);
    unsafe {
        let mut key = HKEY::default();
        let result = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            windows::core::PCWSTR(path.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        );
        if result.0 != 0 {
            return guids;
        }
        for index in 0.. {
            let mut buffer = [0u16; 64];
            let mut length = buffer.len() as u32;
            let result = RegEnumKeyExW(
                key,
                index,
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
                None,
                PWSTR::null(),
                None,
                None,
            );
            if result.0 != 0 {
                break;
            }
            guids.push(String::from_utf16_lossy(&buffer[..length as usize]));
        }
        let _ = RegCloseKey(key);
    }
    guids
}

#[cfg(windows)]
pub enum Effect {
    Applied(f32),
    NotVisible(f32),
    Cancelled,
}

/// Diferencia mínima entre el tono con y sin `Preamp` para dar el EQ por
/// aplicado. La medida real en este equipo es 15,5 dB; 10 dB deja margen para
/// un EAPO con menos ganancia.
#[cfg(windows)]
const MIN_EFFECT_DB: f32 = 10.0;

/// Comprueba que Equalizer APO procesa la salida: mide por loopback el mismo
/// tono de 1 kHz a -30 dBFS con y sin `Preamp: -15 dB`. Restaura el archivo
/// gestionado aunque se cancele.
#[cfg(windows)]
pub fn verify(
    dir: &Path,
    music: &Music,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Effect, String> {
    use std::sync::atomic::Ordering;
    allow_apo_write().map_err(|error| error.to_string())?;
    let guid = device_guid(&music.device_command)
        .ok_or("No hay una línea Device válida")?
        .to_owned();
    let measure = |preamp: f32| -> Result<f32, String> {
        if cancel.load(Ordering::Relaxed) {
            return Err(crate::audio::probe::CANCELLED.into());
        }
        let text = format!("{HEADER}Device: {guid}\r\nPreamp: {preamp:.1} dB\r\n");
        write_text(dir, &text).map_err(|error| error.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(1500));
        if cancel.load(Ordering::Relaxed) {
            return Err(crate::audio::probe::CANCELLED.into());
        }
        crate::audio::probe::tone_level(&music.device, &guid, cancel)
    };
    let outcome = (|| {
        let with = measure(-15.)?;
        let without = measure(0.)?;
        Ok::<_, String>((with, without))
    })();
    let restored = write_managed(dir, music, false);
    restored.map_err(|error| error.to_string())?;
    let (with, without) = match outcome {
        Ok(pair) => pair,
        Err(error) if error == crate::audio::probe::CANCELLED => return Ok(Effect::Cancelled),
        Err(error) => return Err(error),
    };
    let delta = without - with;
    Ok(if delta >= MIN_EFFECT_DB {
        Effect::Applied(delta)
    } else {
        Effect::NotVisible(delta)
    })
}

#[cfg(windows)]
fn registry_string(key: &str, value: &str) -> Option<String> {
    use windows::{
        core::PCWSTR,
        Win32::System::Registry::{
            RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY,
        },
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut buffer = [0u16; 2048];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(value).as_ptr()),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (result.0 == 0).then(|| {
        String::from_utf16_lossy(
            &buffer[..buffer.iter().position(|&x| x == 0).unwrap_or(buffer.len())],
        )
    })
}

#[cfg(windows)]
fn registry_dword(key: &str, value: &str) -> Option<u32> {
    use windows::{
        core::PCWSTR,
        Win32::System::Registry::{
            RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_SUBKEY_WOW6464KEY,
        },
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut data = 0u32;
    let mut size = std::mem::size_of_val(&data) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(value).as_ptr()),
            RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    (result.0 == 0).then_some(data)
}

pub fn config_dir() -> Option<PathBuf> {
    #[cfg(all(windows, not(test)))]
    {
        if let Some(path) =
            registry_string(r"SOFTWARE\EqualizerAPO", "ConfigPath").map(PathBuf::from)
        {
            if path.is_absolute() && path.join("config.txt").is_file() {
                return Some(path);
            }
        }
        // La 1.4.2 ya no trae Configurator.exe: DeviceSelector.exe y Editor.exe
        // son las marcas de una instalación real.
        let program = PathBuf::from(std::env::var_os("ProgramFiles")?).join("EqualizerAPO");
        let installed = [
            "DeviceSelector.exe",
            "Editor.exe",
            "Configurator.exe",
            "EqualizerAPO.dll",
        ]
        .iter()
        .any(|marker| program.join(marker).is_file());
        if installed && program.join("config/config.txt").is_file() {
            return Some(program.join("config"));
        }
    }
    None
}

fn include_line(line: &str) -> bool {
    line.split_once(':').is_some_and(|(command, name)| {
        command.trim().eq_ignore_ascii_case("include") && {
            let name = name.trim().trim_matches('"');
            name.strip_prefix(".\\")
                .or_else(|| name.strip_prefix("./"))
                .unwrap_or(name)
                .eq_ignore_ascii_case("micforge_music.txt")
        }
    })
}

pub fn has_include(dir: &Path) -> io::Result<bool> {
    let text = fs::read_to_string(dir.join("config.txt"))?;
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let included = lines.by_ref().any(include_line);
    if included && lines.any(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
    {
        return Err(io::Error::other(
            "El Include de MicForge debe quedar al final de config.txt",
        ));
    }
    Ok(included)
}

fn allow_apo_write() -> io::Result<()> {
    if crate::isolated() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Modo aislado: Equalizer APO en modo de solo lectura",
        ));
    }
    Ok(())
}

pub fn prepare_include(dir: &Path) -> io::Result<()> {
    allow_apo_write()?;
    match fs::read_to_string(dir.join("micforge_music.txt")) {
        Ok(text) if text.starts_with(HEADER.trim_end()) => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "micforge_music.txt no pertenece a MicForge",
            ))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => write_text(dir, HEADER)?,
        Err(err) => return Err(err),
    }
    add_include(dir)
}

fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_extension(format!(
        "micforge-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn add_include(dir: &Path) -> io::Result<()> {
    allow_apo_write()?;
    let path = dir.join("config.txt");
    let text = fs::read_to_string(&path)?;
    if text
        .trim_start_matches('\u{feff}')
        .lines()
        .any(include_line)
    {
        return Ok(());
    }
    if text.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Codificación de config.txt no compatible",
        ));
    }
    let backup = dir.join("config.txt.micforge.bak");
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
    {
        Ok(mut file) => {
            if let Err(error) = file
                .write_all(text.as_bytes())
                .and_then(|()| file.sync_all())
            {
                drop(file);
                let _ = fs::remove_file(&backup);
                return Err(error);
            }
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let separator = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        newline
    };
    if fs::read_to_string(&path)? != text {
        return Err(io::Error::other("config.txt cambió; vuelve a confirmar"));
    }
    atomic(
        &path,
        format!("{text}{separator}{INCLUDE}{newline}").as_bytes(),
    )
}

pub fn write_managed(dir: &Path, settings: &Music, test: bool) -> io::Result<()> {
    let device_ok = valid_device(settings);
    if device_ok && (settings.active || test) && !has_include(dir)? {
        return Err(io::Error::other("Falta Include en config.txt"));
    }
    if test && !device_ok {
        return Err(io::Error::other("Selecciona un dispositivo válido"));
    }
    write_text(dir, &settings.text(device_ok, test))
}

fn write_text(dir: &Path, text: &str) -> io::Result<()> {
    allow_apo_write()?;
    let path = dir.join("micforge_music.txt");
    match fs::read_to_string(&path) {
        Ok(old) if old == text => return Ok(()),
        Ok(old) if !old.starts_with(HEADER.trim_end()) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "micforge_music.txt no pertenece a MicForge",
            ))
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    atomic(&path, text.as_bytes())
}

pub fn recover(path: &Path) -> Result<bool, Box<dyn std::error::Error>> {
    if crate::isolated() {
        return Ok(false);
    }
    let mut settings = crate::config::load(path)?;
    if !settings.music.pending_restore {
        return Ok(false);
    }
    let dir = config_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "No se encuentra la carpeta de Equalizer APO",
        )
    })?;
    restore(&dir, &mut settings, path)?;
    Ok(true)
}

pub fn restore(
    dir: &Path,
    settings: &mut crate::config::Config,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if settings.music.restore_dir.as_deref() != Some(dir) {
        return Err(
            io::Error::other("La carpeta de Equalizer APO cambió durante la prueba").into(),
        );
    }
    write_managed(dir, &settings.music, false)?;
    settings.music.pending_restore = false;
    let previous_dir = settings.music.restore_dir.take();
    if let Err(error) = crate::config::save(path, settings) {
        settings.music.pending_restore = true;
        settings.music.restore_dir = previous_dir;
        return Err(error);
    }
    Ok(())
}

pub fn recover_logged(path: &Path) {
    if let Err(error) = recover(path) {
        crate::diagnostics::log(path, &format!("EQ música: recuperación pendiente: {error}"));
    }
}

/// Quita la integración con Equalizer APO: guarda una copia de `config.txt`,
/// retira la línea `Include` de MicForge y borra `micforge_music.txt` (solo
/// si es nuestro). Idempotente.
pub fn remove_managed(dir: &Path) -> io::Result<()> {
    allow_apo_write()?;
    let managed = dir.join("micforge_music.txt");
    if managed.is_file() && !fs::read_to_string(&managed)?.starts_with(HEADER.trim_end()) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "micforge_music.txt no pertenece a MicForge",
        ));
    }
    let config_path = dir.join("config.txt");
    let text = fs::read_to_string(&config_path)?;
    if text.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Codificación de config.txt no compatible",
        ));
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let bom = text.starts_with('\u{feff}');
    let mut out = String::new();
    if bom {
        out.push('\u{feff}');
    }
    for line in text.trim_start_matches('\u{feff}').lines() {
        if !include_line(line) {
            out.push_str(line);
            out.push_str(newline);
        }
    }
    if out != text {
        let backup = dir.join("config.txt.micforge.bak");
        let backup = if backup.exists() {
            dir.join("config.txt.micforge-restaurar.bak")
        } else {
            backup
        };
        fs::write(&backup, text.as_bytes())?;
        atomic(&config_path, out.as_bytes())?;
    }
    if managed.is_file() {
        fs::remove_file(&managed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_names_ignore_the_windows_numbering() {
        assert!(same_device(
            "razer Auriculares (2- Realtek(R) Audio)",
            "razer Auriculares",
            "Realtek(R) Audio"
        ));
        assert!(same_device(
            "razer Auriculares (Realtek(R) Audio)",
            "razer Auriculares",
            "Realtek(R) Audio"
        ));
        assert!(same_device(
            "Altavoces (Realtek(R) Audio)",
            "Altavoces",
            "Realtek(R) Audio"
        ));
        assert!(!same_device(
            "Altavoces (2- Realtek(R) Audio)",
            "razer Auriculares",
            "Realtek(R) Audio"
        ));
        assert!(same_device("Altavoces", "Altavoces", "Realtek(R) Audio"));
    }

    #[test]
    fn endpoint_guid_reads_the_device_id() {
        assert_eq!(
            endpoint_guid("{0.0.0.00000000}.{32aca51c-4f63-4a50-9b73-195882c87407}"),
            Some("{32aca51c-4f63-4a50-9b73-195882c87407}")
        );
        assert_eq!(endpoint_guid("{0.0.0.00000000}.nada"), None);
        assert_eq!(endpoint_guid("sin punto"), None);
    }

    #[test]
    fn writable_detects_a_locked_folder() {
        let dir = sandbox();
        assert!(writable(&dir));
        fs::remove_dir_all(dir).unwrap();
    }

    const COMMAND: &str =
        "Device: Altavoces Realtek(R) Audio {4ec270a4-a714-4316-bb4f-60dea848b38a}";

    fn sandbox() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "micforge-music-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn commands_are_scoped_and_disabled_bands_are_omitted() {
        let mut music = Music {
            active: true,
            device_command: COMMAND.into(),
            automatic: false,
            preamp: 5.,
            ..Default::default()
        };
        music.gain[0] = 40.;
        music.gain[1] = 2.5;
        music.enabled[1] = false;
        let text = music.text(true, false);
        assert_eq!(
            text.lines().find(|line| !line.starts_with('#')),
            Some(COMMAND)
        );
        assert!(text.contains("Preamp: 0.0 dB"));
        assert!(text.contains("Filter 1: ON LSC Fc 31 Hz Gain 12.0 dB Q 0.707"));
        assert!(!text.contains("Filter 2:"));
        assert!(text.contains("ON HSC Fc 16000 Hz"));
        assert_eq!(music.text(false, false), HEADER);
        assert_eq!(
            music.text(true, true),
            format!("{HEADER}{COMMAND}\r\nPreamp: -15.0 dB\r\n")
        );
        music.active = false;
        assert_eq!(music.text(true, false), HEADER);
        for command in [
            "",
            "Device: all",
            "Device: Altavoces; all",
            "Device: A\r\nPreamp: 10 dB",
        ] {
            assert!(device_guid(command).is_none());
        }
        assert!(device_guid(&format!("{COMMAND}; all")).is_none());
        assert!(device_guid(&format!("{COMMAND}\nDevice: all")).is_none());
    }

    #[test]
    fn preamp_accounts_for_combined_response_and_clamps_manual_values() {
        let mut music = Music::default();
        assert_eq!(music.attenuation(), 0.);
        music.gain[4] = 6.;
        assert!((-6.1..=-6.).contains(&music.attenuation()));
        music.gain[5] = 6.;
        assert!(music.attenuation() < -6.1);
        music.enabled[4] = false;
        music.enabled[5] = false;
        assert_eq!(music.attenuation(), 0.);
        music.automatic = false;
        music.preamp = -30.;
        assert_eq!(music.attenuation(), -24.);
        music.preamp = f32::NAN;
        assert_eq!(music.attenuation(), 0.);
        music.preamp = -2.35;
        assert!((music.attenuation() + 2.4).abs() < 0.001);
    }

    #[test]
    fn include_preserves_peace_and_foreign_files_and_is_idempotent() {
        let dir = sandbox();
        let root = dir.join("config.txt");
        let original = "\u{feff}# Ajustes\r\nInclude: peace.txt\r\nPreamp: -1 dB";
        fs::write(&root, original).unwrap();
        fs::write(dir.join("micforge_music.txt"), "# Ajeno").unwrap();
        assert!(prepare_include(&dir).is_err());
        assert_eq!(fs::read_to_string(&root).unwrap(), original);
        fs::remove_file(dir.join("micforge_music.txt")).unwrap();
        prepare_include(&dir).unwrap();
        prepare_include(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(&root).unwrap(),
            format!("{original}\r\n{INCLUDE}\r\n")
        );
        assert_eq!(
            fs::read_to_string(dir.join("config.txt.micforge.bak")).unwrap(),
            original
        );
        assert!(has_include(&dir).unwrap());
        fs::write(
            &root,
            format!("{original}\r\n{INCLUDE}\r\nFilter: ON PK Fc 100 Hz Gain 1.0 dB Q 1\r\n"),
        )
        .unwrap();
        assert!(has_include(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replacement_and_recovery_leave_the_marker_on_failure() {
        let dir = sandbox();
        let path = dir.join("micforge.toml");
        let old: crate::config::Config = toml::from_str("[dsp]\ngain = 7.0").unwrap();
        assert_eq!(old.dsp.gain, 7.);
        assert!(!old.music.active && old.music.automatic && !old.music.pending_restore);
        let mut app = old;
        app.music.pending_restore = true;
        app.music.restore_dir = Some(dir.clone());
        crate::config::save(&path, &app).unwrap();
        let transient = Music {
            device_command: COMMAND.into(),
            ..Default::default()
        };
        write_text(&dir, &transient.text(true, true)).unwrap();
        assert!(restore(Path::new("different"), &mut app, &path).is_err());
        assert!(app.music.pending_restore);
        restore(&dir, &mut app, &path).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("micforge_music.txt")).unwrap(),
            HEADER
        );
        let restored = crate::config::load(&path).unwrap();
        assert!(!restored.music.pending_restore && restored.music.restore_dir.is_none());
        assert_eq!(restored.dsp.gain, 7.);
        assert!(!dir.read_dir().unwrap().any(|e| e
            .unwrap()
            .path()
            .extension()
            .is_some_and(|ext| ext == "tmp")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn remove_managed_quita_el_include_con_copia_y_es_idempotente() {
        let dir = sandbox();
        let original = format!("Include: peace.txt\r\nPreamp: -1 dB\r\n{INCLUDE}\r\n");
        fs::write(dir.join("config.txt"), &original).unwrap();
        fs::write(dir.join("micforge_music.txt"), HEADER).unwrap();
        remove_managed(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("config.txt")).unwrap(),
            "Include: peace.txt\r\nPreamp: -1 dB\r\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("config.txt.micforge.bak")).unwrap(),
            original
        );
        assert!(!dir.join("micforge_music.txt").exists());
        remove_managed(&dir).unwrap();
        fs::write(dir.join("micforge_music.txt"), "# Ajeno").unwrap();
        assert!(remove_managed(&dir).is_err());
        assert!(dir.join("micforge_music.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
