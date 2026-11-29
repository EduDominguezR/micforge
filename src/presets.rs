use crate::{config::Dsp, dsp::sanitize};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

const LIMIT: usize = 64;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Selection {
    pub name: Option<String>,
    pub modified: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EqPreset {
    pub name: String,
    pub gain: [f32; 5],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MicPreset {
    pub name: String,
    pub gain: f32,
    pub high_pass_hz: f32,
    pub denoise_strength: f32,
    pub gate_open: f32,
    pub gate_close: f32,
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub makeup: f32,
    pub ceiling: f32,
    pub eq: Option<[f32; 5]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "preset", rename_all = "snake_case")]
pub enum Preset {
    Eq(EqPreset),
    Mic(MicPreset),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Eq,
    Mic,
}

impl Preset {
    pub fn name(&self) -> &str {
        match self {
            Self::Eq(p) => &p.name,
            Self::Mic(p) => &p.name,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Eq(_) => Kind::Eq,
            Self::Mic(_) => Kind::Mic,
        }
    }

    pub fn rename(&mut self, name: String) {
        match self {
            Self::Eq(p) => p.name = name,
            Self::Mic(p) => p.name = name,
        }
    }

    pub fn capture(kind: Kind, name: String, dsp: &Dsp, include_eq: bool) -> Self {
        match kind {
            Kind::Eq => Self::Eq(EqPreset {
                name,
                gain: dsp.eq_gain,
            }),
            Kind::Mic => Self::Mic(MicPreset {
                name,
                gain: dsp.gain,
                high_pass_hz: dsp.high_pass_hz,
                denoise_strength: dsp.denoise_strength,
                gate_open: dsp.gate_open,
                gate_close: dsp.gate_close,
                threshold: dsp.threshold,
                ratio: dsp.ratio,
                attack: dsp.attack,
                release: dsp.release,
                makeup: dsp.makeup,
                ceiling: dsp.ceiling,
                eq: include_eq.then_some(dsp.eq_gain),
            }),
        }
    }

    pub fn apply(&self, dsp: &mut Dsp) {
        match self {
            Self::Eq(p) => dsp.eq_gain = p.gain,
            Self::Mic(p) => {
                dsp.gain = p.gain;
                dsp.high_pass_hz = p.high_pass_hz;
                dsp.denoise_strength = p.denoise_strength;
                dsp.gate_open = p.gate_open;
                dsp.gate_close = p.gate_close;
                dsp.threshold = p.threshold;
                dsp.ratio = p.ratio;
                dsp.attack = p.attack;
                dsp.release = p.release;
                dsp.makeup = p.makeup;
                dsp.ceiling = p.ceiling;
                if let Some(eq) = p.eq {
                    dsp.eq_gain = eq;
                }
            }
        }
        sanitize(dsp);
    }

    fn validate(&self) -> Result<(), String> {
        let name = self.name();
        if name != name.trim()
            || !(1..=32).contains(&name.chars().count())
            || name.chars().any(char::is_control)
            || name_key(name) == "personalizado"
        {
            return Err("Usa un nombre de 1 a 32 caracteres, sin espacios iniciales o finales ni caracteres de control. «Personalizado» está reservado.".into());
        }
        let mut dsp = Dsp::default();
        self.apply(&mut dsp);
        let with_eq = matches!(self, Self::Mic(p) if p.eq.is_some());
        if *self != Self::capture(self.kind(), name.into(), &dsp, with_eq) {
            return Err("El preset contiene valores no finitos o fuera de rango.".into());
        }
        Ok(())
    }

    pub fn includes_eq(&self) -> bool {
        match self {
            Self::Eq(_) => true,
            Self::Mic(p) => p.eq.is_some(),
        }
    }
}

fn name_key(name: &str) -> String {
    name.to_lowercase()
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    #[serde(default)]
    users: Vec<Preset>,
}

impl Store {
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::load_checked(path).map_err(|error| error.to_string())
    }

    pub fn load_or_recover(path: &Path) -> Result<(Self, Option<String>), String> {
        match Self::load_checked(path) {
            Ok(store) => Ok((store, None)),
            Err(error) if !matches!(&error, ReadError::Io(io) if io.kind() != io::ErrorKind::InvalidData) =>
            {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos();
                let backup = path.with_extension(format!("toml.corrupt-{stamp}"));
                fs::hard_link(path, &backup).map_err(|e| e.to_string())?;
                fs::remove_file(path).map_err(|e| e.to_string())?;
                Ok((
                    Self::default(),
                    Some(format!(
                        "Se guardó la biblioteca dañada en {}. Ya puedes guardar presets nuevos.",
                        backup.display()
                    )),
                ))
            }
            Err(error) => Err(error.to_string()),
        }
    }

    fn load_checked(path: &Path) -> Result<Self, ReadError> {
        let mut parsed = match read_toml::<Self>(path) {
            Ok(value) => value,
            Err(ReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error),
        };
        let mut store = Self::default();
        for item in parsed.users.drain(..) {
            store.put(item, false).map_err(ReadError::Invalid)?;
        }
        Ok(store)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if path.try_exists().map_err(|e| e.to_string())? {
            Self::load(path)?;
        }
        write_toml(path, self, true)
    }

    pub fn user(&self, kind: Kind, name: &str) -> Option<&Preset> {
        let key = name_key(name);
        self.users
            .iter()
            .find(|p| p.kind() == kind && name_key(p.name()) == key)
    }

    pub fn entries(&self, kind: Kind) -> Vec<Preset> {
        factory(kind)
            .into_iter()
            .chain(self.users.iter().filter(|p| p.kind() == kind).cloned())
            .collect()
    }

    pub fn find(&self, kind: Kind, name: &str) -> Option<Preset> {
        self.user(kind, name).cloned().or_else(|| {
            factory(kind)
                .into_iter()
                .find(|p| name_key(p.name()) == name_key(name))
        })
    }

    pub fn reconcile(&self, kind: Kind, selection: &mut Selection) {
        if let Some(name) = &selection.name {
            if let Some(preset) = self.find(kind, name) {
                selection.name = Some(preset.name().into());
            } else {
                *selection = Selection::default();
            }
        }
    }

    pub fn put(&mut self, preset: Preset, overwrite: bool) -> Result<(), String> {
        preset.validate()?;
        let kind = preset.kind();
        let key = name_key(preset.name());
        if factory(kind).iter().any(|p| name_key(p.name()) == key) {
            return Err("Ese nombre pertenece a un preset de fábrica.".into());
        }
        if let Some(old) = self
            .users
            .iter_mut()
            .find(|p| p.kind() == kind && name_key(p.name()) == key)
        {
            if !overwrite {
                return Err("Ya hay un preset de usuario con ese nombre.".into());
            }
            *old = preset;
        } else {
            if self.users.iter().filter(|p| p.kind() == kind).count() == LIMIT {
                return Err("El límite es de 64 presets de usuario por tipo.".into());
            }
            self.users.push(preset);
        }
        Ok(())
    }

    pub fn remove(&mut self, kind: Kind, name: &str) -> Result<Preset, String> {
        let key = name_key(name);
        let index = self
            .users
            .iter()
            .position(|p| p.kind() == kind && name_key(p.name()) == key)
            .ok_or("Elige un preset de usuario.")?;
        Ok(self.users.remove(index))
    }

    pub fn rename(
        &mut self,
        kind: Kind,
        old: &str,
        new: String,
        overwrite: bool,
    ) -> Result<(), String> {
        let mut next = self.clone();
        let mut preset = next.remove(kind, old)?;
        preset.rename(new);
        next.put(preset, overwrite)?;
        *self = next;
        Ok(())
    }
}

pub fn import(path: &Path) -> Result<Preset, String> {
    let preset = read_toml::<Preset>(path).map_err(|e| e.to_string())?;
    preset.validate()?;
    Ok(preset)
}

pub fn export(path: &Path, preset: &Preset, replace: bool) -> Result<(), String> {
    preset.validate()?;
    write_toml(path, preset, replace)
}

enum ReadError {
    Io(io::Error),
    Toml(toml::de::Error),
    Large,
    Invalid(String),
}
impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::Toml(error) => write!(f, "{error}"),
            Self::Large => f.write_str("El archivo supera 256 KiB."),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, ReadError> {
    let mut text = String::new();
    fs::File::open(path)
        .map_err(ReadError::Io)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(ReadError::Io)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(ReadError::Large);
    }
    toml::from_str(&text).map_err(ReadError::Toml)
}

fn write_toml(path: &Path, value: &impl Serialize, replace: bool) -> Result<(), String> {
    use std::{
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let text = crate::config::stable_toml(value).map_err(|e| e.to_string())?;
    let name = format!(
        "{}.{}.{}.tmp",
        path.file_name()
            .ok_or("Falta el nombre del preset.")?
            .to_string_lossy(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let tmp = path.with_file_name(name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        written?;
        if replace {
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path)?;
        }
        Ok::<_, io::Error>(())
    })();
    let _ = fs::remove_file(&tmp);
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
#[test]
fn recovers_library_without_touching_an_orphaned_temp() {
    let dir = std::env::temp_dir().join(format!("micforge-preset-recovery-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let library = dir.join("presets.toml");
    let orphan = dir.join("presets.toml.tmp");
    fs::write(&library, "users = [").unwrap();
    fs::write(&orphan, "incomplete").unwrap();
    let (store, warning) = Store::load_or_recover(&library).unwrap();
    assert!(warning.is_some());
    assert!(!library.exists());
    store.save(&library).unwrap();
    assert_eq!(fs::read_to_string(&orphan).unwrap(), "incomplete");
    let backup = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("presets.toml.corrupt-")
        })
        .unwrap();
    assert_eq!(fs::read_to_string(backup.path()).unwrap(), "users = [");
    fs::remove_dir_all(dir).unwrap();
}

fn factory(kind: Kind) -> Vec<Preset> {
    match kind {
        Kind::Eq => EQ_FACTORY.iter().map(|&(name, gain)| Preset::Eq(EqPreset { name: name.into(), gain })).collect(),
        Kind::Mic => MIC_FACTORY.iter().map(|&(name, values)| {
            let [gain, high_pass_hz, denoise_strength, gate_open, gate_close, threshold, ratio, attack, release, ceiling] = values;
            Preset::Mic(MicPreset {
                name: name.into(), gain, high_pass_hz, denoise_strength, gate_open,
                gate_close, threshold, ratio, attack, release, ceiling, makeup: 2.0,
                eq: None,
            })
        }).collect(),
    }
}

// Punto de partida para calibrar a oído; ajustar al micrófono y a la voz.
const EQ_FACTORY: [(&str, [f32; 5]); 8] = [
    ("Plano", [0.0; 5]),
    ("Voz clara", [-3.0, -2.0, 0.0, 2.5, 1.5]),
    ("Streaming cálido", [1.5, -1.5, 0.0, 2.0, 1.0]),
    ("Podcast/locución", [2.0, -1.0, 0.0, 1.5, 0.5]),
    ("Micrófono oscuro o apagado", [-4.0, -3.0, 1.0, 4.0, 3.0]),
    ("Laptop/auriculares", [-6.0, -3.0, 1.0, 3.0, 2.0]),
    ("Competitivo", [-6.0, -3.0, 1.0, 3.0, 0.0]),
    ("Reducir sibilancia", [-4.0, -2.0, 0.0, 1.0, -3.0]),
];
type MicFactory = (&'static str, [f32; 10]);
// Ganancia, HPF, RNNoise, gate (2), compresor (4) y techo.
const MIC_FACTORY: [MicFactory; 7] = [
    (
        "Mic bajo (boost)",
        [12.0, 80.0, 0.70, -45.0, -50.0, -18.0, 3.0, 8.0, 120.0, -1.0],
    ),
    (
        "Dinámico",
        [10.0, 80.0, 0.70, -42.0, -48.0, -18.0, 3.0, 6.0, 120.0, -1.0],
    ),
    (
        "Condensador USB",
        [3.0, 100.0, 1.0, -50.0, -56.0, -20.0, 2.5, 8.0, 140.0, -1.5],
    ),
    (
        "Auriculares/headset",
        [12.0, 120.0, 1.0, -38.0, -44.0, -16.0, 4.0, 5.0, 100.0, -2.0],
    ),
    (
        "Laptop integrado",
        [14.0, 140.0, 1.0, -36.0, -42.0, -16.0, 4.0, 5.0, 110.0, -2.0],
    ),
    (
        "Streaming",
        [6.0, 90.0, 0.85, -46.0, -52.0, -18.0, 3.0, 8.0, 160.0, -1.5],
    ),
    (
        "Sala ruidosa",
        [8.0, 120.0, 1.0, -34.0, -42.0, -18.0, 3.0, 8.0, 120.0, -2.0],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path =
                std::env::temp_dir().join(format!("micforge-test-{}-{stamp}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn factory_presets_are_valid_unique_and_within_eq_bounds() {
        let mut names = std::collections::HashSet::new();
        for kind in [Kind::Eq, Kind::Mic] {
            for preset in factory(kind) {
                preset.validate().unwrap();
                assert!(names.insert(name_key(preset.name())));
                let mut dsp = Dsp::default();
                preset.apply(&mut dsp);
                if kind == Kind::Mic {
                    assert!(dsp.gate_open - dsp.gate_close >= 5.0);
                }
                for i in 0..500 {
                    let hz = 20.0 * 1000.0_f32.powf(i as f32 / 499.0);
                    assert!(
                        crate::dsp::eq_db_at(&dsp, hz).abs() <= 12.0,
                        "{} a {hz} Hz",
                        preset.name()
                    );
                }
            }
        }
        assert_eq!(names.len(), 15);
    }

    fn eq(name: &str, gain: f32) -> Preset {
        Preset::Eq(EqPreset {
            name: name.into(),
            gain: [gain; 5],
        })
    }

    #[test]
    fn persists_renames_duplicates_deletes_and_repairs_reference() {
        let temp = TempDir::new();
        let path = temp.path().join("presets.toml");
        let mut store = Store::load(&path).unwrap();
        store.put(eq("Mi voz", 2.0), false).unwrap();
        store
            .put(
                Preset::capture(Kind::Mic, "USB propio".into(), &Dsp::default(), false),
                false,
            )
            .unwrap();
        store.save(&path).unwrap();
        let mut store = Store::load(&path).unwrap();
        assert_eq!(store.user(Kind::Eq, "MI VOZ"), Some(&eq("Mi voz", 2.0)));
        store
            .rename(Kind::Eq, "Mi voz", "Mi EQ".into(), false)
            .unwrap();
        let mut copy = store.user(Kind::Eq, "Mi EQ").unwrap().clone();
        copy.rename("Copia".into());
        store.put(copy, false).unwrap();
        assert!(store
            .rename(Kind::Eq, "Mi EQ", "Copia".into(), false)
            .is_err());
        store.remove(Kind::Eq, "Mi EQ").unwrap();
        store.save(&path).unwrap();
        let store = Store::load(&path).unwrap();
        assert!(store.user(Kind::Eq, "Copia").is_some());
        assert!(store.user(Kind::Mic, "USB propio").is_some());
        let mut selected = Selection {
            name: Some("Mi EQ".into()),
            modified: true,
        };
        store.reconcile(Kind::Eq, &mut selected);
        assert!(selected.name.is_none() && !selected.modified);
    }

    #[test]
    fn leaves_a_corrupt_library_untouched() {
        let temp = TempDir::new();
        let path = temp.path().join("presets.toml");
        fs::write(&path, "[inválido").unwrap();
        assert!(Store::load(&path).is_err());
        assert!(Store::default().save(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[inválido");
    }

    #[test]
    fn validates_import_export_factory_names_duplicates_and_limit() {
        let temp = TempDir::new();
        let path = temp.path().join("profile.toml");
        export(&path, &eq("Escucha", 0.5), false).unwrap();
        let item = import(&path).unwrap();
        assert_eq!(item, eq("Escucha", 0.5));
        assert!(export(&path, &eq("Otro", 0.0), false).is_err());
        for invalid in [eq("Ruido", 12.1), eq("Ruido", f32::NAN)] {
            fs::write(&path, toml::to_string(&invalid).unwrap()).unwrap();
            assert!(import(&path).is_err());
        }
        let mut store = Store::default();
        store.put(item, false).unwrap();
        assert!(store.put(eq("ESCUCHA", 0.5), false).is_err());
        assert!(store.put(eq("pLaNo", 0.5), true).is_err());
        for i in 1..LIMIT {
            store.put(eq(&format!("Preset {i}"), 0.5), false).unwrap();
        }
        assert!(store.put(eq("Demasiados", 0.0), false).is_err());
        let previous = toml::from_str::<crate::config::Config>("[dsp]\ngain = 5.0").unwrap();
        assert_eq!(previous.dsp.gain, 5.0);
        assert!(previous.eq_preset.name.is_none() && previous.mic_preset.name.is_none());
        assert!(!previous.eq_preset.modified && !previous.mic_preset.modified);
    }
}
