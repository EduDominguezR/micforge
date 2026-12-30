use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Dsp {
    pub enabled: [bool; 7],
    pub gain: f32,
    pub high_pass_hz: f32,
    pub gate_open: f32,
    pub gate_close: f32,
    pub gate_attack: f32,
    pub gate_hold: f32,
    pub gate_release: f32,
    pub gate_use_vad: bool,
    pub denoise_strength: f32,
    pub eq_hz: [f32; 5],
    pub eq_gain: [f32; 5],
    pub eq_q: [f32; 5],
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub makeup: f32,
    pub ceiling: f32,
    pub lookahead_ms: f32,
}

impl Default for Dsp {
    fn default() -> Self {
        Self {
            enabled: [true; 7],
            gain: 6.0,
            high_pass_hz: 80.0,
            gate_open: -40.0,
            gate_close: -45.0,
            gate_attack: 3.0,
            gate_hold: 85.0,
            gate_release: 140.0,
            gate_use_vad: false,
            denoise_strength: 1.0,
            eq_hz: [100.0, 330.0, 1000.0, 3300.0, 8500.0],
            eq_gain: [0.0; 5],
            eq_q: [0.707, 1.0, 1.0, 1.0, 0.707],
            threshold: -16.0,
            ratio: 3.0,
            attack: 8.0,
            release: 120.0,
            makeup: 2.0,
            ceiling: -1.0,
            lookahead_ms: 3.0,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: usize,
    pub variant: usize,
    pub accent: usize,
    pub theme_schema: u8,
    pub start_with_windows: bool,
    pub auto_start_audio: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub mute_hotkey: bool,
    pub config_open: bool,
    pub eq_preset: crate::presets::Selection,
    pub mic_preset: crate::presets::Selection,
    pub audio: Audio,
    pub dsp: Dsp,
    pub music: crate::music::Music,
    pub setup: Setup,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub completed: bool,
    pub pending_post_reboot: bool,
    pub trusted_vb_cert_installed: bool,
    pub vbcable_installed_by_micforge: bool,
    pub eapo_installed_by_micforge: bool,
    pub dismissed: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio {
    pub input: String,
    pub cable: String,
    pub monitor_device: String,
    pub auto_reconnect: bool,
    pub first_probe_done: bool,
    pub strongest_channel: bool,
    pub playback_buffer_ms: u32,
    /// Subida automática vista en una sesión, pendiente de repetirse en otra.
    pub pending_buffer_ms: u32,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            input: String::new(),
            cable: String::new(),
            monitor_device: String::new(),
            auto_reconnect: false,
            first_probe_done: false,
            strongest_channel: false,
            playback_buffer_ms: 35,
            pending_buffer_ms: 0,
        }
    }
}

impl Audio {
    /// A raise becomes the persisted target only when the same target appears in
    /// a second session; an isolated dropout leaves it pending.
    pub fn confirm_buffer_raise(&mut self, next: u32) -> bool {
        if next > self.playback_buffer_ms && self.pending_buffer_ms == next {
            self.playback_buffer_ms = next;
            self.pending_buffer_ms = 0;
            true
        } else {
            if next > self.playback_buffer_ms {
                self.pending_buffer_ms = next;
            }
            false
        }
    }
}

pub fn settings_path() -> io::Result<PathBuf> {
    // Costura de prueba sin cambio de comportamiento: las pruebas pueden
    // fijar MICFORGE_CONFIG_PATH a una copia desechable bajo %TEMP%.
    if let Some(path) = std::env::var_os("MICFORGE_CONFIG_PATH") {
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }
    #[cfg(windows)]
    {
        // F2: nunca se copia un `config.toml` junto al ejecutable. Si no
        // existe configuración en %APPDATA%, `load` devuelve los defectos
        // y el primer guardado la crea allí. Los paquetes solo distribuyen
        // `config.example.toml`.
        appdata_settings()
    }
    #[cfg(not(windows))]
    Ok(std::env::current_dir()?.join("config.toml"))
}

#[cfg(windows)]
fn appdata_settings() -> io::Result<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Falta APPDATA"))?;
    let directory = PathBuf::from(base).join("MicForge");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("config.toml"))
}

pub fn load(path: &Path) -> Result<Config, Box<dyn std::error::Error>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(error) => Err(error.into()),
    }
}

pub fn save(path: &Path, config: &Config) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    let data = stable_toml(config)?;
    let temp = path.with_extension("toml.tmp");
    {
        let mut file = fs::File::create(&temp)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&temp, path)?;
    Ok(())
}

pub(crate) fn stable_toml(value: &impl Serialize) -> Result<String, toml::ser::Error> {
    fn round(value: &mut toml::Value) {
        match value {
            toml::Value::Float(value) if value.is_finite() => {
                let rounded = (*value * 10_000.0).round() / 10_000.0;
                *value = if rounded == 0.0 { 0.0 } else { rounded };
            }
            toml::Value::Table(values) => values.iter_mut().for_each(|(_, value)| round(value)),
            toml::Value::Array(values) => values.iter_mut().for_each(round),
            _ => (),
        }
    }

    let mut document = toml::Value::try_from(value)?;
    round(&mut document);
    toml::to_string_pretty(&document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_f32_serialization_round_trips_without_decimal_noise() {
        let mut settings = Config::default();
        settings.dsp.denoise_strength = 0.1;
        settings.dsp.eq_gain = [-1.23456, -0.00001, 0.10006, 0.3, 1.0];
        let text = stable_toml(&settings).unwrap();
        assert!(text.contains("denoise_strength = 0.1\n"));
        assert!(!text.contains("0.100000001"));
        let loaded: Config = toml::from_str(&text).unwrap();
        assert_eq!(loaded.dsp.eq_gain, [-1.2346, 0.0, 0.1001, 0.3, 1.0]);
        assert_eq!(stable_toml(&loaded).unwrap(), text);
    }

    #[test]
    fn partial_toml_preserves_defaults_and_invalid_values_are_handled() {
        let mut config: Config =
            toml::from_str("[dsp]\ngain=300.0\ndenoise_strength=-1.0").unwrap();
        crate::dsp::sanitize(&mut config.dsp);
        assert_eq!(config.dsp.gain, 20.0);
        assert_eq!(config.dsp.denoise_strength, 0.0);
        assert_eq!(config.audio.playback_buffer_ms, 35);
        assert!(toml::from_str::<Config>("[dsp]\ngain='muy alto'").is_err());
    }

    #[test]
    fn buffer_raise_persists_only_after_a_second_session() {
        let mut first = Audio::default();
        assert!(!first.confirm_buffer_raise(40));
        assert_eq!(first.playback_buffer_ms, 35);
        assert_eq!(first.pending_buffer_ms, 40);
        let text = toml::to_string(&first).unwrap();
        let mut second: Audio = toml::from_str(&text).unwrap();
        assert!(second.confirm_buffer_raise(40));
        assert_eq!(second.playback_buffer_ms, 40);
        assert_eq!(second.pending_buffer_ms, 0);
        assert!(!second.confirm_buffer_raise(40));
    }

    #[test]
    fn persists_theme_and_replaces_previous_settings() {
        let path =
            std::env::temp_dir().join(format!("micforge-config-{}.toml", std::process::id()));
        let mut config = Config {
            theme: 1,
            variant: 3,
            ..Config::default()
        };
        config.dsp.gain = 12.0;
        save(&path, &config).unwrap();
        config.variant = 1;
        save(&path, &config).unwrap();
        let loaded = load(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(
            (loaded.theme, loaded.variant, loaded.dsp.gain),
            (1, 1, 12.0)
        );
    }

    /// PARTE A (F1): los defectos del producto son apagados y el buffer es 35.
    #[test]
    fn defaults_son_apagados_y_buffer_35() {
        let config = Config::default();
        assert!(!config.auto_start_audio);
        assert!(!config.audio.auto_reconnect);
        assert_eq!(config.audio.playback_buffer_ms, 35);
        assert_eq!(config.audio.pending_buffer_ms, 0);
    }

    /// F1: un archivo ausente devuelve los defectos (sin arrancar solo).
    #[test]
    fn load_de_archivo_ausente_devuelve_defectos() {
        let path = std::env::temp_dir().join(format!(
            "micforge-config-ausente-{}.toml",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        let config = load(&path).unwrap();
        assert!(!config.auto_start_audio);
        assert!(!config.audio.auto_reconnect);
        assert_eq!(config.audio.playback_buffer_ms, 35);
    }

    /// F1: los valores explícitos del usuario se conservan tal cual.
    #[test]
    fn load_conserva_valores_explicitos() {
        let config: Config = toml::from_str(
            "auto_start_audio = true\n[audio]\nauto_reconnect = true\nplayback_buffer_ms = 20\n",
        )
        .unwrap();
        assert!(config.auto_start_audio);
        assert!(config.audio.auto_reconnect);
        assert_eq!(config.audio.playback_buffer_ms, 20);
    }

    /// F1/F2: el ejemplo distribuido parsea y en los campos auditados
    /// coincide con `Config::default()` (sin `config.toml` en el paquete).
    #[test]
    fn config_example_coincide_con_default_en_campos_auditados() {
        let text = include_str!("../../config.example.toml");
        let config: Config = toml::from_str(text).unwrap();
        let default = Config::default();
        assert_eq!(config.auto_start_audio, default.auto_start_audio);
        assert_eq!(config.audio.auto_reconnect, default.audio.auto_reconnect);
        assert_eq!(
            config.audio.playback_buffer_ms,
            default.audio.playback_buffer_ms
        );
        assert_eq!(
            config.audio.pending_buffer_ms,
            default.audio.pending_buffer_ms
        );
        assert_eq!(config.dsp.gain, default.dsp.gain);
        assert_eq!(config.theme, default.theme);
    }

    /// C4/F2: ningún paquete debe llevar un `config.toml` personal. La
    /// raíz del repo debe contener solo el ejemplo distribuible.
    #[test]
    fn el_paquete_no_contiene_config_personal() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(root.join("config.example.toml").is_file());
        assert!(
            !root.join("config.toml").exists()
                || root.join("config.toml").canonicalize().is_ok_and(|path| {
                    path != root.join("config.toml").canonicalize().unwrap_or_default()
                }),
            "config.toml en la raíz del repo: debe eliminarse del paquete"
        );
    }
}
