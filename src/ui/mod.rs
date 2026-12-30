mod music_ui;
#[cfg(windows)]
pub(crate) mod native;
mod plot;
mod preset_ui;
mod theme;

use crate::{audio, config, dsp, Dropdown, Navigation, Studio, Theme};
use i_slint_backend_winit::WinitWindowAccessor;
use slint::{ComponentHandle, Model, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};
use theme::{model, strings};

const BOOT_TEXT: &str = "NEURAL LINK ESTABLISHED";

#[cfg(any(windows, test))]
struct Scope {
    back: [plot::Plot; 2],
    next: usize,
    trails: [[f32; 96]; 3],
    last_wave: Option<[f32; 480]>,
    last_style: Option<(slint::Color, slint::Color, bool)>,
    text_at: Option<Instant>,
    scope_tick: u8,
    /// Ventana Hann (480) y coeficientes Goertzel (48) precalculados una
    /// sola vez: dependen solo de la frecuencia, no de la señal (F4).
    hann: [f32; 480],
    goertzel_coeffs: [f32; 48],
}

#[cfg(any(windows, test))]
impl Scope {
    fn new() -> Self {
        let hann: [f32; 480] =
            std::array::from_fn(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 479.0).cos());
        let goertzel_coeffs: [f32; 48] = std::array::from_fn(|bin| {
            let hz = 100.0 * 180.0_f32.powf(bin as f32 / 47.0);
            2.0 * (std::f32::consts::TAU * hz / dsp::RATE as f32).cos()
        });
        Self {
            back: std::array::from_fn(|_| plot::Plot::new()),
            next: 0,
            trails: [[0.5; 96]; 3],
            last_wave: None,
            last_style: None,
            text_at: None,
            scope_tick: 0,
            hann,
            goertzel_coeffs,
        }
    }
}

#[cfg(any(windows, test))]
fn meter(db: f32) -> f32 {
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[cfg(any(windows, test))]
fn spectrum(wave: &[f32; 480], hann: &[f32; 480], coefficients: &[f32; 48]) -> [f32; 48] {
    let window: [f32; 480] = std::array::from_fn(|i| wave[i] * hann[i]);
    std::array::from_fn(|bin| {
        let coefficient = coefficients[bin];
        let (last, previous) = window.iter().fold((0.0, 0.0), |(last, previous), &x| {
            (x + coefficient * last - previous, last)
        });
        let strength = (last * last + previous * previous - coefficient * last * previous)
            .max(0.0)
            .sqrt()
            / 120.0;
        0.985 - meter(dsp::db(strength)) * 0.96
    })
}

#[derive(Clone, Copy, Default)]
struct PendingTheme {
    theme: Option<usize>,
    variant: Option<usize>,
    accent: Option<usize>,
}

#[cfg(windows)]
#[derive(Default)]
struct ProbeLevels {
    input: std::sync::atomic::AtomicU32,
    processed: std::sync::atomic::AtomicU32,
    stale: std::sync::atomic::AtomicBool,
}

#[cfg(windows)]
fn cable_probe_status(peak: f32, input_db: f32, processed_db: f32) -> (i32, &'static str) {
    if peak > 1e-3 {
        (0, "Hay señal en la captura del cable.")
    } else if input_db <= -60.0 {
        (
            1,
            "La prueba no recibió voz. Habla durante la comprobación.",
        )
    } else if processed_db <= -60.0 {
        (1, "Hay entrada pero el procesamiento está en silencio. Revisa el mute y la puerta de ruido.")
    } else {
        (
            2,
            "Hay señal procesada, pero no se detectó en la captura del cable. Revisa la ruta.",
        )
    }
}

impl PendingTheme {
    fn is_none(&self) -> bool {
        self.theme.is_none() && self.variant.is_none() && self.accent.is_none()
    }
}

struct State {
    config: config::Config,
    presets: crate::presets::Store,
    presets_writable: bool,
    path: PathBuf,
    assets: PathBuf,
    params: Arc<dsp::Parameters>,
    devices: audio::Devices,
    #[cfg(windows)]
    device_scan: Option<(u64, String, std::sync::mpsc::Receiver<DeviceScan>)>,
    #[cfg(windows)]
    scan_generation: u64,
    #[cfg(windows)]
    cable_report: String,
    dirty: Option<Instant>,
    writable: bool,
    music_dirty: bool,
    boot: Option<Instant>,
    feedback: Option<(String, Instant, Instant)>,
    minimized: bool,
    clip_until: Option<Instant>,
    glitch_until: Option<Instant>,
    preview_until: Option<Instant>,
    pending: PendingTheme,
    #[cfg(windows)]
    engine: Option<audio::Engine>,
    #[cfg(windows)]
    probe_levels: Option<Arc<ProbeLevels>>,
    #[cfg(windows)]
    reconnect_at: Option<Instant>,
    #[cfg(windows)]
    retry_step: usize,
    #[cfg(windows)]
    desktop: Option<native::Desktop>,
    #[cfg(windows)]
    hidden_to_tray: bool,
    #[cfg(windows)]
    scope: Scope,
}

#[cfg(windows)]
type DeviceScan = (Result<audio::Devices, String>, crate::cable::Report);

#[cfg(windows)]
fn enumerate_devices() -> DeviceScan {
    (audio::devices(), crate::cable::detect_for_ui())
}

impl State {
    fn feedback(&mut self, text: String) {
        let now = Instant::now();
        let start = self
            .feedback
            .as_ref()
            .filter(|(old, _, last)| {
                now.duration_since(*last) < Duration::from_millis(240)
                    && old.split(':').next() == text.split(':').next()
            })
            .map_or(now, |(_, start, _)| *start);
        self.feedback = Some((text, start, now));
    }

    fn touch(&mut self) {
        self.dirty = Some(Instant::now());
    }

    fn save(&mut self, ui: &Studio) {
        if self.dirty.take().is_some() && self.writable {
            if let Err(error) = config::save(&self.path, &self.config) {
                ui.set_status(format!("No se pudo guardar config.toml. {error}").into());
            }
        }
    }

    #[cfg(windows)]
    fn apply_device_scan(
        &mut self,
        ui: &Studio,
        (devices, report): DeviceScan,
        startup: bool,
        preserve_output: bool,
    ) {
        use crate::cable::CableState;
        let status = match report.state {
            CableState::Ready => crate::CableStatus::Ready,
            CableState::DisabledOrHidden => crate::CableStatus::DisabledOrHidden,
            CableState::Missing => crate::CableStatus::Missing,
            CableState::Unknown(_) => crate::CableStatus::Unknown,
        };
        if startup {
            crate::diagnostics::log(&self.path, &report.details);
        }
        self.cable_report = report.details;
        ui.set_cable_state(status);
        ui.set_missing_capture(report.missing_capture);
        if startup
            && !ui.get_setup_wizard_open()
            && crate::setup::should_show_wizard(
                if report.missing_capture {
                    &CableState::DisabledOrHidden
                } else {
                    &report.state
                },
                true,
                crate::setup::eapo_present(),
                &self.config.setup,
            )
        {
            open_setup_wizard(ui);
        }
        match devices {
            Ok(devices) if !startup && devices == self.devices => return,
            Ok(devices) => self.devices = devices,
            Err(error) => {
                crate::diagnostics::log(&self.path, &error);
                ui.set_status(format!("No se pudieron listar los dispositivos. {error}").into());
                return;
            }
        }
        let dropdown = ui.global::<Dropdown>();
        self.invalidate_probe();
        if dropdown.get_open() && (3..=5).contains(&dropdown.get_owner()) {
            dropdown.invoke_close();
        }
        ui.set_probe_verdict(false);
        if !preserve_output && self.engine.is_none() {
            self.migrate_output(ui, startup);
        }
        let devices = &self.devices;
        ui.set_inputs(strings(&devices.inputs));
        ui.set_headphones(strings(
            std::iter::once("Sin monitor").chain(devices.monitors.iter().map(String::as_str)),
        ));
        ui.set_input_index(devices.selection(&self.config.audio, 0));
        ui.set_headphone_index(devices.selection(&self.config.audio, 2));
        self.show_outputs(ui);
        if startup || (!ui.get_running() && !ui.get_retrying()) {
            ui.set_status(
                if devices.inputs.is_empty() {
                    "Conecta un micrófono y vuelve a buscar dispositivos."
                } else {
                    ""
                }
                .into(),
            );
        }
        self.update_hud(ui);
    }

    #[cfg(windows)]
    fn refresh_devices(&mut self, ui: &Studio) {
        if self.device_scan.is_some() {
            return;
        }
        self.scan_generation = self.scan_generation.wrapping_add(1);
        let generation = self.scan_generation;
        let (send, receive) = std::sync::mpsc::channel();
        let weak = ui.as_weak();
        match std::thread::Builder::new().spawn(move || {
            let _ = send.send(enumerate_devices());
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_devices_enumerated());
        }) {
            Ok(_) => {
                self.device_scan = Some((generation, self.config.audio.cable.clone(), receive));
                ui.set_refreshing_devices(true);
                ui.set_status("Detectando dispositivos…".into());
            }
            Err(error) => {
                ui.set_status(format!("No se pudieron listar los dispositivos. {error}").into())
            }
        }
    }

    /// Aplica el resultado del escaneo solo si su generación sigue siendo
    /// la vigente (un escaneo obsoleto nunca pisa una selección más nueva).
    #[cfg(windows)]
    fn apply_scanned_devices(
        &mut self,
        ui: &Studio,
        generation: u64,
        previous_output: &str,
        scan: DeviceScan,
    ) {
        if generation != self.scan_generation {
            return;
        }
        self.device_scan = None;
        ui.set_refreshing_devices(false);
        let preserve_output = self.config.audio.cable != previous_output;
        self.apply_device_scan(ui, scan, generation == 1, preserve_output);
    }

    fn output_names<'a>(&'a self, ui: &Studio) -> impl Iterator<Item = &'a String> {
        let all = ui.get_show_all_outputs();
        let chosen = &self.config.audio.cable;
        let devices = &self.devices;
        devices
            .cables
            .iter()
            .filter(move |name| all || devices.capture_for(name).is_some() || *name == chosen)
            .chain(
                devices
                    .monitors
                    .iter()
                    .filter(move |name| all || *name == chosen),
            )
    }

    fn output_label(&self, name: &str) -> String {
        if audio::virtual_endpoint(name, true) && self.devices.capture_for(name).is_none() {
            format!("{name} (sin par de grabación)")
        } else {
            name.to_owned()
        }
    }

    fn show_outputs(&self, ui: &Studio) {
        let labels: Vec<String> = self
            .output_names(ui)
            .map(|name| self.output_label(name))
            .collect();
        let chosen = self.output_label(&self.config.audio.cable);
        let index = if self.config.audio.cable.is_empty() {
            if labels.is_empty() {
                -1
            } else {
                0
            }
        } else {
            labels
                .iter()
                .position(|label| *label == chosen)
                .map_or(-1, |i| i as i32)
        };
        ui.set_cables(strings(labels));
        ui.set_cable_index(index);
        self.show_output_validity(ui);
    }

    fn show_output_validity(&self, ui: &Studio) {
        let selected = self.devices.selected_output(&self.config.audio);
        ui.set_output_valid(selected.is_some());
        #[cfg(any(windows, test))]
        {
            ui.set_unrecognized_output(
                selected.is_some_and(|name| !audio::virtual_endpoint(name, true)),
            );
            ui.set_unpaired_output(selected.is_some_and(|name| {
                audio::virtual_endpoint(name, true) && self.devices.capture_for(name).is_none()
            }));
        }
    }

    #[cfg(windows)]
    fn migrate_output(&mut self, ui: &Studio, startup: bool) {
        let current = self.config.audio.cable.clone();
        let exists = self.devices.cables.contains(&current);
        // A live selection made with "Mostrar todas las salidas" is respected.
        if !startup && exists {
            return;
        }
        if self.devices.capture_for(&current).is_some() {
            return;
        }
        let Some(best) = self.devices.preferred_cable().cloned() else {
            return;
        };
        if best == current {
            return;
        }
        self.config.audio.cable = best.clone();
        self.touch();
        ui.set_probe_verdict(false);
        let message = if current.is_empty() {
            format!("Salida virtual elegida: {best}.")
        } else {
            format!("Cambiada la salida a {best}: {current} no tiene par de grabación.")
        };
        crate::diagnostics::log(&self.path, &format!("Migración de salida: {message}"));
        self.feedback(message);
    }

    #[cfg(windows)]
    fn update_hud(&self, ui: &Studio) {
        use crate::CableStatus;
        let capture = self
            .devices
            .selected_output(&self.config.audio)
            .and_then(|output| self.devices.capture_for(output));
        let hint = match capture {
            Some(capture) => format!("En Discord/OBS elige: {capture}"),
            None => "Sin par de grabación: activa la captura del cable en Sonido.".to_owned(),
        };
        if ui.get_capture_hint().as_str() != hint {
            ui.set_capture_hint(hint.into());
        }
        if ui.get_probing_output() {
            ui.set_hud_state(0);
            let text = "Probando la salida. Habla o reproduce audio.";
            if ui.get_hud_text().as_str() != text {
                ui.set_hud_text(text.into());
            }
            return;
        }
        if ui.get_probe_verdict()
            && ui.get_output_valid()
            && ui.get_cable_state() == crate::CableStatus::Ready
        {
            return;
        }
        let (state, text) = match (
            ui.get_cable_state(),
            capture,
            ui.get_output_valid(),
            ui.get_running(),
        ) {
            (CableStatus::Missing, ..) => (
                2,
                "No encuentro el cable virtual. Instálalo o actívalo en Sonido.",
            ),
            (CableStatus::Unknown, ..) => (2, "No pude comprobar el cable. Pulsa Reparar."),
            (CableStatus::DisabledOrHidden, ..) => {
                (2, "El cable está instalado pero desactivado en Sonido.")
            }
            (CableStatus::Unchecked, ..) => (1, "Comprobando el cable…"),
            (_, None, ..) => (
                1,
                "Esta salida no tiene par de grabación. Elige otra o actívala en Sonido.",
            ),
            (_, Some(_), false, _) => (
                2,
                "La salida elegida no es válida. Elige la salida virtual.",
            ),
            (_, Some(_), true, false) => (0, "Todo listo. Pulsa Iniciar para procesar tu voz."),
            (_, Some(_), true, true) => (0, "Procesamiento activo. Puedes probar la salida."),
        };
        ui.set_hud_state(state);
        if ui.get_hud_text().as_str() != text {
            ui.set_hud_text(text.into());
        }
    }

    fn change_device(&mut self, ui: &Studio, group: i32, index: i32) {
        ui.set_probe_verdict(false);
        #[cfg(windows)]
        self.invalidate_probe();
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        if group == 1 {
            let Some(name) = self.output_names(ui).nth(index).cloned() else {
                return;
            };
            if audio::virtual_endpoint(&name, true) && self.devices.capture_for(&name).is_none() {
                let message =
                    format!("{name} no tiene par de grabación; Discord/OBS no recibirán audio.");
                crate::diagnostics::log(&self.path, &message);
                self.feedback(message);
            }
            self.config.audio.cable = name;
            ui.set_cable_index(index as i32);
            self.show_output_validity(ui);
            #[cfg(windows)]
            self.update_hud(ui);
            self.touch();
            return;
        }
        let (names, config) = match group {
            0 => (&self.devices.inputs, &mut self.config.audio.input),
            2 => (
                &self.devices.monitors,
                &mut self.config.audio.monitor_device,
            ),
            _ => return,
        };
        if group == 2 && index == 0 {
            config.clear();
            self.params.monitor.store(false, Relaxed);
            ui.set_monitor(false);
        } else if let Some(name) = names.get(if group == 2 { index - 1 } else { index }) {
            *config = name.clone();
        } else {
            return;
        }
        match group {
            0 => ui.set_input_index(index as i32),
            _ => ui.set_headphone_index(index as i32),
        }
        self.show_output_validity(ui);
        self.touch();
    }

    #[cfg(windows)]
    fn toggle_engine(&mut self, ui: &Studio) {
        ui.set_probe_verdict(false);
        self.invalidate_probe();
        let was_retrying = self.reconnect_at.take().is_some();
        ui.set_retrying(false);
        self.retry_step = 0;
        if self.engine.take().is_some() {
            self.scope.last_wave = None;
            self.scope.trails = [[0.5; 96]; 3];
            self.clip_until = None;
            self.glitch_until = None;
            reset_visual(ui);
            ui.set_running(false);
            ui.set_status("Procesamiento detenido.".into());
            self.update_hud(ui);
            return;
        }
        if was_retrying {
            ui.set_status("Reintentos cancelados.".into());
        } else {
            self.start_engine(ui, true);
        }
    }

    #[cfg(windows)]
    fn schedule_retry(&mut self, ui: &Studio, now: Instant) {
        if !self.config.audio.auto_reconnect {
            return;
        }
        ui.set_retrying(true);
        let seconds = [2, 5, 10, 30][self.retry_step];
        self.retry_step = (self.retry_step + 1).min(3);
        self.reconnect_at = Some(now + Duration::from_secs(seconds));
        ui.set_status(
            format!("Se perdió la conexión de audio. Reconectando en {seconds} s…").into(),
        );
    }

    #[cfg(windows)]
    fn retry_if_due(&mut self, ui: &Studio, now: Instant, start: impl FnOnce(&mut Self) -> bool) {
        if !self.config.audio.auto_reconnect {
            self.reconnect_at = None;
            self.retry_step = 0;
            ui.set_retrying(false);
        } else if self.reconnect_at.is_some_and(|due| now >= due) {
            self.reconnect_at = None;
            if !start(self) {
                self.schedule_retry(ui, now);
            }
        }
    }

    #[cfg(windows)]
    fn start_engine(&mut self, ui: &Studio, log_failure: bool) -> bool {
        match audio::Engine::start(&self.config.audio, &self.config.dsp, self.params.clone()) {
            Ok(engine) => {
                self.engine = Some(engine);
                ui.set_running(true);
                if self.retry_step != 0 {
                    crate::diagnostics::log(&self.path, "Audio recuperado después de reintentar");
                }
                self.retry_step = 0;
                self.reconnect_at = None;
                ui.set_retrying(false);
                ui.set_status("Procesamiento activo.".into());
                true
            }
            Err(error) => {
                if log_failure {
                    crate::diagnostics::log(&self.path, &error);
                }
                ui.set_status(format!("No se pudo iniciar el audio. {error}").into());
                false
            }
        }
    }

    #[cfg(not(windows))]
    fn toggle_engine(&mut self, _: &Studio) {}

    #[cfg(windows)]
    fn invalidate_probe(&mut self) {
        if let Some(levels) = self.probe_levels.take() {
            levels.stale.store(true, Relaxed);
        }
    }

    #[cfg(windows)]
    fn probe_output(&mut self, ui: &Studio) {
        if ui.get_probing_output() {
            return;
        }
        let Some(capture) = self
            .devices
            .selected_output(&self.config.audio)
            .and_then(|output| self.devices.capture_for(output))
            .map(str::to_owned)
        else {
            self.feedback("No hay captura pareada para probar la salida.".into());
            self.update_hud(ui);
            return;
        };
        if self.engine.is_none() && !self.start_engine(ui, true) {
            return;
        }
        let levels = Arc::new(ProbeLevels::default());
        self.probe_levels = Some(levels.clone());
        ui.set_probe_verdict(false);
        ui.set_probing_output(true);
        ui.set_hud_state(0);
        ui.set_hud_text(format!("Probando {capture} durante 2 s…").into());
        crate::diagnostics::log(&self.path, &format!("Prueba de salida: {capture}"));
        let weak = ui.as_weak();
        let log = self.path.clone();
        if let Err(error) = std::thread::Builder::new().spawn(move || {
            let result = audio::probe_capture(&capture, Duration::from_secs(2), &levels.stale);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_probing_output(false);
                if levels.stale.load(Relaxed) || !ui.get_running() {
                    return;
                }
                match result {
                    Ok(peak) => {
                        let db = 20.0 * peak.max(1e-6).log10();
                        let level = |peak: &std::sync::atomic::AtomicU32| {
                            dsp::db(f32::from_bits(peak.load(Relaxed)))
                        };
                        let input = level(&levels.input);
                        let processed = level(&levels.processed);
                        let (state, message) = cable_probe_status(peak, input, processed);
                        crate::diagnostics::log(
                            &log,
                            &format!(
                                "Prueba de salida: entrada {input:.1}, procesada {processed:.1}, cable {db:.1} dBFS. {message}",
                            ),
                        );
                        ui.set_hud_state(state);
                        ui.set_hud_text(message.into());
                    }
                    Err(error) => {
                        crate::diagnostics::log(&log, &format!("Prueba de salida: {error}"));
                        ui.set_hud_state(2);
                        ui.set_hud_text(format!("No pude probar la salida. {error}").into());
                    }
                }
                ui.set_probe_verdict(true);
            });
        }) {
            self.invalidate_probe();
            ui.set_probing_output(false);
            ui.set_status(format!("No se pudo iniciar la prueba: {error}").into());
        }
    }

    #[cfg(windows)]
    fn repair(&mut self, ui: &Studio) {
        self.invalidate_probe();
        let was_running = self.engine.is_some();
        let old_input = self.config.audio.input.clone();
        let old_cable = self.config.audio.cable.clone();
        let old_monitor = self.config.audio.monitor_device.clone();
        self.apply_device_scan(ui, enumerate_devices(), false, false);
        let mut changes = Vec::new();
        if !self.devices.inputs.contains(&self.config.audio.input) {
            if let Some(name) = self
                .devices
                .default_input
                .clone()
                .or_else(|| self.devices.inputs.first().cloned())
            {
                self.config.audio.input = name;
                self.touch();
            }
        }
        if self.devices.capture_for(&self.config.audio.cable).is_none() {
            if let Some(best) = self.devices.preferred_cable().cloned() {
                self.config.audio.cable = best;
                self.touch();
            }
        }
        if !self.config.audio.monitor_device.is_empty()
            && !self
                .devices
                .monitors
                .contains(&self.config.audio.monitor_device)
        {
            self.config.audio.monitor_device.clear();
            self.touch();
        }
        if old_input != self.config.audio.input {
            changes.push(format!("micrófono → {}", self.config.audio.input));
        }
        if old_cable != self.config.audio.cable {
            changes.push(format!("salida → {}", self.config.audio.cable));
        }
        if old_monitor != self.config.audio.monitor_device {
            changes.push("audífonos reiniciados".to_owned());
        }
        if was_running {
            self.engine = None;
            ui.set_running(false);
            if self.start_engine(ui, false) {
                changes.push("motor reiniciado".to_owned());
            }
        }
        let message = if changes.is_empty() {
            "Reparado: no había nada que cambiar.".to_owned()
        } else {
            format!("Reparado: {}.", changes.join(", "))
        };
        self.feedback(message.clone());
        crate::diagnostics::log(&self.path, &format!("Reparar: {message}"));
        self.update_hud(ui);
        self.probe_output(ui);
    }

    fn check_engine(&mut self, ui: &Studio) {
        let now = Instant::now();
        if self.engine.as_ref().is_some_and(audio::Engine::failed) {
            self.invalidate_probe();
            crate::diagnostics::log(&self.path, "WASAPI perdió la conexión");
            self.engine = None;
            if self.config.audio.auto_reconnect {
                self.schedule_retry(ui, now);
            } else {
                ui.set_status(
                    "WASAPI perdió la conexión. Actualiza los dispositivos y vuelve a iniciar."
                        .into(),
                );
            }
            self.clip_until = None;
            self.glitch_until = None;
            reset_visual(ui);
            ui.set_running(false);
        }

        if self.reconnect_at.is_some() {
            self.retry_if_due(ui, now, |state| state.start_engine(ui, false));
        }
        if let Some(change) = self.engine.as_mut().and_then(audio::Engine::adapt_buffer) {
            match change {
                audio::Change::Raised(next) => {
                    self.config.audio.confirm_buffer_raise(next);
                }
                audio::Change::Lowered(next) => {
                    self.config.audio.playback_buffer_ms = next;
                    self.config.audio.pending_buffer_ms = 0;
                }
            }
            self.touch();
            if self.minimized {
                self.save(ui);
            }
        }
        if self.minimized {
            // Oculto en la bandeja: nada de tocar propiedades ni repintar.
            return;
        }
        self.update_hud(ui);
        let latency = if let Some(engine) = &self.engine {
            // Estimación (no medición): 20 ms de trama RNNoise + gate
            // (2×attack acotado) + lookahead + buffer objetivo + retardos
            // WASAPI de captura y cable. La latencia medida de extremo a
            // extremo queda NO VERIFICADA sin hardware/VB-CABLE (ver
            // docs/manual-windows-checklist.md). Nunca se muestra una
            // cifra hardcodeada como si fuera medida.
            let dsp = &self.config.dsp;
            let buffer = engine.buffer_ms().clamp(10, 100) as f32;
            let algorithm =
                20.0 + (2.0 * dsp.gate_attack).clamp(2.0, 12.0) + dsp.lookahead_ms + buffer;
            let wasapi = engine.wasapi_latency_ms();
            if wasapi > 0.0 {
                format!("Est. ≈{:.0} ms", algorithm + wasapi)
            } else {
                format!("Est. ≈{algorithm:.0} ms + WASAPI")
            }
        } else {
            String::new()
        };
        if ui.get_latency().as_str() != latency {
            ui.set_latency(latency.into());
        }
    }

    fn frame(&mut self, ui: &Studio, origin: Instant) {
        let now = Instant::now();
        if self
            .dirty
            .is_some_and(|modified| now.duration_since(modified) >= Duration::from_millis(420))
        {
            self.save(ui);
        }

        if ui
            .window()
            .with_winit_window(|window| window.is_minimized() == Some(true))
            .unwrap_or(false)
        {
            self.minimized = true;
            #[cfg(windows)]
            if self.config.minimize_to_tray && !self.hidden_to_tray {
                if let Some(desktop) = self.desktop.as_mut() {
                    if desktop.set_tray(true).is_ok() {
                        if ui.hide().is_ok() {
                            self.hidden_to_tray = true;
                        } else {
                            let _ = desktop.set_tray(false);
                        }
                    }
                }
            }
            #[cfg(windows)]
            if let Some(engine) = &mut self.engine {
                engine.discard_visual();
            }
            return;
        }

        self.minimized = false;
        if let Some(start) = self.boot {
            let elapsed = now.duration_since(start).as_millis();
            if elapsed >= 1700 {
                ui.set_startup("".into());
                self.boot = None;
            } else {
                let visible = (elapsed as usize / 43 + 1).min(BOOT_TEXT.len());
                ui.set_startup(BOOT_TEXT[..visible].into());
            }
        }

        if let Some((text, start, last)) = &self.feedback {
            let elapsed = now.duration_since(*start).as_millis();
            if now.duration_since(*last).as_millis() > 2200 {
                self.feedback = None;
                ui.set_feedback("".into());
            } else {
                ui.set_feedback(
                    text.chars()
                        .take(elapsed as usize / 18 + 1)
                        .collect::<String>()
                        .into(),
                );
            }
        }

        let preview = self.preview_until.filter(|until| now < *until);
        if preview.is_none() && self.preview_until.take().is_some() {
            baseline(ui);
            #[cfg(windows)]
            {
                self.scope.last_wave = None;
                self.scope.trails = [[0.5; 96]; 3];
            }
        }
        if self.config.theme == 1 && self.config.variant == 1 {
            let blink = origin.elapsed().as_millis() % 920 < 460;
            if ui.get_cyber_cursor() != blink {
                ui.set_cyber_cursor(blink);
            }
        }
        #[cfg(windows)]
        if let Some(until) = preview {
            let shift = until.saturating_duration_since(now).as_secs_f32() * 27.0;
            let wave: [f32; 96] =
                std::array::from_fn(|i| 0.5 + (i as f32 * 0.17 + shift).sin() * 0.13);
            let theme = ui.global::<Theme>();
            let plot = &mut self.scope.back[self.scope.next];
            self.scope.next ^= 1;
            plot.clear();
            plot.ghosts(&self.scope.trails);
            plot.trace(&wave, theme.get_accent(), 2.0);
            self.scope.trails.rotate_right(1);
            self.scope.trails[0] = wave;
            ui.set_scope_image(plot.snapshot());
        }
        #[cfg(windows)]
        if let Some(sample) = self.engine.as_mut().and_then(audio::Engine::latest) {
            if ui.get_probing_output() {
                if let Some(levels) = &self.probe_levels {
                    let peak = |db: f32| 10.0_f32.powf(db / 20.0).to_bits();
                    levels.input.fetch_max(peak(sample.input_db), Relaxed);
                    levels.processed.fetch_max(peak(sample.output_db), Relaxed);
                }
            }
            if sample.clipped {
                if self.clip_until.is_none_or(|until| now >= until) {
                    self.glitch_until = Some(now + Duration::from_millis(100));
                }
                self.clip_until = Some(now + Duration::from_millis(600));
            }
            if preview.is_none() {
                render_signal(ui, sample, &mut self.scope);
            }
        }
        ui.set_rgb_split(self.glitch_until.is_some_and(|until| now < until));
        let clipped = preview.is_some() || self.clip_until.is_some_and(|until| now < until);
        if clipped != ui.get_clipped() {
            ui.set_clipped(clipped);
        }
    }
}

fn show_dynamics(ui: &Studio, dsp: &config::Dsp) {
    ui.set_dynamics(model(vec![
        dsp.threshold,
        dsp.ratio,
        dsp.attack,
        dsp.release,
    ]));
}

fn frequency_label(frequency: f32) -> String {
    if frequency >= 1000.0 {
        let value = frequency / 1000.0;
        let text = if (value - value.round()).abs() < 0.05 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        format!("{} kHz", text.replace('.', ","))
    } else {
        format!("{frequency:.0} Hz")
    }
}

fn eq_display(ui: &Studio, settings: &config::Dsp) {
    ui.set_band_labels(strings(settings.eq_hz.map(frequency_label)));
    ui.set_stage_values(model(settings.enabled.to_vec()));
    show_eq_curve(ui, settings);
    ui.set_gate_threshold(settings.gate_open);
    ui.set_gain(settings.gain);
    ui.set_gain_text(format!("+{:.1} dB", settings.gain).into());
}

fn show_eq_curve(ui: &Studio, settings: &config::Dsp) {
    let response: [f32; 129] = std::array::from_fn(|i| {
        let progress = i as f32 / 128.0;
        let frequency = 20.0 * 1000.0_f32.powf(progress);
        dsp::eq_db_at(settings, frequency)
    });
    let peak = response.iter().map(|db| db.abs()).fold(0.0, f32::max);
    let range = (peak / 0.9).max(20.0);
    let height = |db| 0.5 - db / (2.0 * range);
    let values = response.map(height);
    ui.set_eq_db_range(range);
    let mut plot = plot::Plot::new();
    if ui.get_theme_index() == 0 {
        let accent = ui.global::<Theme>().get_accent();
        plot.response(
            &values,
            [
                theme::color(0xf28468),
                theme::color(0x88c9aa),
                theme::color(0x94c2ff),
            ]
            .map(|stop| stop.mix(&accent, 0.84)),
        );
    } else if ui.get_theme_index() == 2 {
        let theme = ui.global::<Theme>();
        let accent = theme.get_accent();
        let secondary = theme.get_secondary();
        plot.response(&values, [accent, secondary, secondary]);
        for (frequency, gain) in settings
            .eq_hz
            .into_iter()
            .zip(settings.eq_gain)
            .filter(|_| settings.enabled[3])
        {
            plot.node(
                (frequency / 20.0).log10() / 3.0,
                height(dsp::eq_db_at(settings, frequency)).clamp(0.0, 1.0),
                if gain > 0.0 { accent } else { secondary },
            );
        }
    } else {
        plot.trace(&values, theme::color(0xffffff), 1.7);
    }
    ui.set_eq_image(plot.image());
}

#[cfg(windows)]
fn reset_visual(ui: &Studio) {
    ui.set_input_meter(0.0);
    ui.set_output_meter(0.0);
    ui.set_gate_open(false);
    ui.set_clipped(false);
    ui.set_input_text("— dBFS".into());
    ui.set_output_text("— dBFS".into());
    ui.set_reduction_text("0.0 dB".into());
    baseline(ui);
}

fn baseline(ui: &Studio) {
    let mut plot = plot::Plot::new();
    plot.trace(&[0.5, 0.5], ui.global::<Theme>().get_accent(), 1.3);
    ui.set_scope_image(plot.image());
}

#[cfg(any(windows, test))]
fn render_signal(ui: &Studio, sample: dsp::Snapshot, scope: &mut Scope) {
    let db_text = |db: f32| {
        if db < -95.0 {
            "— dBFS".to_owned()
        } else {
            format!("{db:.1} dBFS")
        }
    };
    let mut input_meter = meter(sample.input_db);
    let mut output_meter = meter(sample.output_db);
    if ui.get_theme_index() == 2 {
        // AeroDeck ya muestra estos niveles en 24 y 7 pasos, respectivamente.
        input_meter = (input_meter * 24.0).round() / 24.0;
        output_meter = (output_meter * 7.0).round() / 7.0;
    }
    if ui.get_input_meter() != input_meter {
        ui.set_input_meter(input_meter);
    }
    if ui.get_output_meter() != output_meter {
        ui.set_output_meter(output_meter);
    }
    let input = db_text(sample.input_db);
    let due = scope
        .text_at
        .is_none_or(|at| at.elapsed() >= Duration::from_millis(200));
    if due {
        scope.text_at = Some(Instant::now());
    }
    if due && ui.get_input_text().as_str() != input {
        ui.set_input_text(input.into());
    }
    let output = db_text(sample.output_db);
    let reduction = format!("{:.1} dB", sample.reduction_db);
    if due && ui.get_output_text().as_str() != output {
        ui.set_output_text(output.into());
    }
    if due && ui.get_reduction_text().as_str() != reduction {
        ui.set_reduction_text(reduction.into());
    }
    if ui.get_gate_open() != sample.open {
        ui.set_gate_open(sample.open);
    }

    let wave: [f32; 96] = std::array::from_fn(|i| {
        let peak = sample.wave[i * 5..i * 5 + 5]
            .iter()
            .copied()
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        0.5 - peak * if ui.get_theme_index() == 1 { 0.2 } else { 0.46 }
    });
    // El osciloscopio se repinta a 20 fps sobre el tick de 30 fps: 2 de cada 3.
    scope.scope_tick = (scope.scope_tick + 1) % 3;
    if scope.scope_tick == 0 {
        return;
    }
    let theme = ui.global::<Theme>();
    let secondary = theme.get_secondary();
    let opacity = |color: slint::Color, alpha| {
        slint::Color::from_argb_u8(alpha, color.red(), color.green(), color.blue())
    };
    let trail_active = sample.output_db > -32.0 && ui.get_theme_index() == 1;
    let style = (theme.get_accent(), secondary, trail_active);
    if scope.last_wave == Some(sample.wave)
        && scope.last_style == Some(style)
        && (!trail_active || scope.trails == [wave; 3])
    {
        return;
    }
    scope.last_wave = Some(sample.wave);
    scope.last_style = Some(style);
    let plot = &mut scope.back[scope.next];
    scope.next ^= 1;
    plot.clear();
    if ui.get_theme_index() == 1 {
        plot.trace(&wave, opacity(secondary, 30), 4.0);
    } else {
        let magnitudes = spectrum(&sample.wave, &scope.hann, &scope.goertzel_coeffs);
        plot.trace(&magnitudes, opacity(secondary, 70), 1.0);
    }
    if sample.output_db > -32.0 && ui.get_theme_index() == 1 {
        plot.ghosts(&scope.trails);
    }
    scope.trails.rotate_right(1);
    scope.trails[0] = wave;
    plot.trace(&wave, theme.get_accent(), 1.4);
    ui.set_scope_image(plot.snapshot());
}

fn apply_pending(ui: &Studio, state: &Rc<RefCell<State>>) {
    let (config, assets, refresh, theme_changed) = {
        let Ok(mut current) = state.try_borrow_mut() else {
            return;
        };
        let pending = std::mem::take(&mut current.pending);
        if pending.is_none() {
            return;
        }
        if let Some(theme) = pending.theme {
            current.config.theme = theme;
            current.config.variant = 0;
        }
        if let Some(variant) = pending.variant {
            current.config.variant = variant;
        }
        if let Some(accent) = pending.accent {
            current.config.accent = accent;
        }
        theme::normalize(&mut current.config);
        (
            current.config.clone(),
            current.assets.clone(),
            pending.theme.is_some() || pending.variant.is_some(),
            pending.theme.is_some(),
        )
    };
    ui.global::<Dropdown>().set_open(false);
    theme::apply(ui, &config, &assets, refresh);
    show_eq_curve(ui, &config.dsp);
    if !ui.get_running() {
        baseline(ui);
    }
    if theme_changed {
        ui.set_startup("".into());
    }
    let presets = state
        .try_borrow()
        .ok()
        .map(|current| current.presets_view(ui));
    if let Some(presets) = presets {
        preset_ui::render_presets(ui, &presets);
    }
    if let Ok(mut current) = state.try_borrow_mut() {
        if theme_changed {
            current.boot = (config.theme == 1).then(Instant::now);
        }
        current.touch();
    }
}

/// Encola un cambio de tema para aplicarlo después de que el callback de Slint
/// haya terminado. Cambiar `theme-index` dentro del callback destruye el deck
/// que contiene al selector y deja el foco apuntando a un padre liberado.
fn queue_theme(ui: &Studio, state: &Rc<RefCell<State>>, change: impl FnOnce(&mut PendingTheme)) {
    let mut pending = PendingTheme::default();
    change(&mut pending);
    queue_pending(ui, state, pending, 0);
}

fn queue_pending(ui: &Studio, state: &Rc<RefCell<State>>, pending: PendingTheme, attempt: u32) {
    let merged = match state.try_borrow_mut() {
        Ok(mut current) => {
            let p = &mut current.pending;
            p.theme = pending.theme.or(p.theme);
            p.variant = pending.variant.or(p.variant);
            p.accent = pending.accent.or(p.accent);
            true
        }
        Err(_) if attempt < 3 => false,
        Err(_) => {
            if let Ok(current) = state.try_borrow() {
                crate::diagnostics::log(&current.path, "Cambio de tema descartado: estado ocupado");
            }
            return;
        }
    };
    if !merged {
        let weak = ui.as_weak();
        let state = state.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(ui) = weak.upgrade() {
                queue_pending(&ui, &state, pending, attempt + 1);
            }
        });
        return;
    }
    let weak = ui.as_weak();
    let state = state.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            apply_pending(&ui, &state);
        }
    });
}

/// Aplica el estado de silencio de forma explícita e idempotente.
/// Escribe de inmediato en `params.mute` (fuente única de verdad atómica) sin
/// depender de `RefCell<State>`, actualiza la UI y sincroniza la bandeja con
/// reintentos acotados si el `RefCell` está ocupado.
/// Nota de diseño: el silencio no se persiste entre sesiones en `config.toml`.
fn apply_mute(
    ui: &Studio,
    state: &Rc<RefCell<State>>,
    params: &Arc<dsp::Parameters>,
    log_path: &Path,
    muted: bool,
    source: &str,
) {
    params.mute.store(muted, Relaxed);
    ui.set_muted(muted);
    crate::diagnostics::log(
        log_path,
        &format!("mute: source={source} requested={muted} applied=true"),
    );
    #[cfg(windows)]
    sync_tray_mute(state, params, log_path, muted, 0);
    #[cfg(not(windows))]
    let _ = (state, params, log_path);
}

#[cfg(windows)]
fn sync_tray_mute(
    state: &Rc<RefCell<State>>,
    params: &Arc<dsp::Parameters>,
    log_path: &Path,
    requested: bool,
    attempt: u32,
) {
    let target = params.mute.load(Relaxed);
    if let Ok(mut guard) = state.try_borrow_mut() {
        if let Some(desktop) = guard.desktop.as_mut() {
            let _ = desktop.set_muted(target);
        }
        return;
    }
    if attempt < 5 {
        let state = state.clone();
        let params = params.clone();
        let log_path = log_path.to_path_buf();
        Timer::single_shot(Duration::from_millis(10), move || {
            sync_tray_mute(&state, &params, &log_path, requested, attempt + 1);
        });
    } else {
        crate::diagnostics::log(
            log_path,
            &format!(
                "mute: no se pudo sincronizar la bandeja tras {attempt} reintentos (requested={requested}, current={target})"
            ),
        );
    }
}

/// Reintenta un callback cuyo `State` está prestado (p. ej. porque un setter
/// de Slint ha reentrado) con retardo cero, hasta 10 veces; al rendirse deja
/// una línea en el registro en vez de perder la acción en silencio.
fn defer_state_callback<F>(
    ui_weak: slint::Weak<Studio>,
    state: Rc<RefCell<State>>,
    run: F,
    attempt: u32,
) where
    F: Fn(&mut State, &Studio) + 'static,
{
    let weak = ui_weak.clone();
    let state2 = state.clone();
    Timer::single_shot(Duration::ZERO, move || {
        let Some(ui) = weak.upgrade() else { return };
        if let Ok(mut guard) = state2.try_borrow_mut() {
            run(&mut guard, &ui);
            return;
        }
        if attempt < 10 {
            defer_state_callback(ui_weak, state, run, attempt + 1);
            return;
        }
        let message = "Callback descartado tras 10 reintentos: estado ocupado";
        if let Ok(current) = state.try_borrow() {
            crate::diagnostics::log(&current.path, message);
        } else if let Ok(path) = crate::config::settings_path() {
            crate::diagnostics::log(&path, message);
        }
    });
}

fn save_nonblocking(state: &Rc<RefCell<State>>, ui: &Studio, log_path: &Path) -> bool {
    if let Ok(mut guard) = state.try_borrow_mut() {
        guard.save(ui);
        true
    } else {
        crate::diagnostics::log(
            log_path,
            "shutdown: config no guardada porque State estaba prestado (try_borrow_mut falló)",
        );
        false
    }
}

fn run_shutdown_steps(
    log_path: &Path,
    timeout: Duration,
    hide_window: impl FnOnce(),
    save_config: impl FnOnce() -> bool,
    stop_engine: impl FnOnce(),
    cleanup_desktop: impl FnOnce(),
    on_timeout: impl FnOnce(&'static str) + Send + 'static,
) {
    let start = Instant::now();
    let t0 = Instant::now();
    hide_window();
    crate::diagnostics::log(
        log_path,
        &format!("shutdown: hide_window {} ms", t0.elapsed().as_millis()),
    );

    let t1 = Instant::now();
    let saved = save_config();
    crate::diagnostics::log(
        log_path,
        &format!(
            "shutdown: save_config saved={saved} {} ms",
            t1.elapsed().as_millis()
        ),
    );

    let t2 = Instant::now();
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done_watchdog = done.clone();
    let remaining = timeout.saturating_sub(start.elapsed());
    let watchdog = std::thread::Builder::new()
        .name("micforge-shutdown-watchdog".into())
        .spawn(move || {
            let deadline = Instant::now() + remaining;
            while !done_watchdog.load(Relaxed) {
                let now = Instant::now();
                if now >= deadline {
                    on_timeout("stop_engine");
                    return;
                }
                std::thread::sleep((deadline - now).min(Duration::from_millis(20)));
            }
        });
    stop_engine();
    done.store(true, Relaxed);
    if let Ok(handle) = watchdog {
        let _ = handle.join();
    }
    crate::diagnostics::log(
        log_path,
        &format!("shutdown: stop_engine {} ms", t2.elapsed().as_millis()),
    );

    let t3 = Instant::now();
    cleanup_desktop();
    crate::diagnostics::log(
        log_path,
        &format!(
            "shutdown: cleanup_desktop {} ms (total {} ms)",
            t3.elapsed().as_millis(),
            start.elapsed().as_millis()
        ),
    );
}

#[cfg(windows)]
fn perform_shutdown(ui: &Studio, state: &Rc<RefCell<State>>, log_path: &Path, timeout: Duration) {
    if let Ok(mut current) = state.try_borrow_mut() {
        if current.config.music.pending_restore {
            music_ui::cancel_running_check();
            music_ui::restore_on_close(&mut current);
        } else {
            // El archivo gestionado se mantiene al cerrar (salvo apagado del
            // interruptor, que escribe solo la cabecera); ver flush_on_close.
            music_ui::flush_on_close(&mut current);
        }
    }
    let log_for_timeout = log_path.to_path_buf();
    run_shutdown_steps(
        log_path,
        timeout,
        || {
            let _ = ui.hide();
        },
        || save_nonblocking(state, ui, log_path),
        || {
            let engine = state
                .try_borrow_mut()
                .ok()
                .and_then(|mut guard| guard.engine.take());
            drop(engine);
        },
        || {
            if let Ok(mut guard) = state.try_borrow_mut() {
                if let Some(mut desktop) = guard.desktop.take() {
                    let _ = desktop.set_hotkey(false);
                    let _ = desktop.set_tray(false);
                }
            }
        },
        move |pending_step| {
            crate::diagnostics::log(
                &log_for_timeout,
                &format!(
                    "shutdown: límite de {} ms superado; paso pendiente='{pending_step}'; terminando con exit(0)",
                    timeout.as_millis()
                ),
            );
            std::process::exit(0);
        },
    );
}

#[cfg(windows)]
fn open_setup_wizard(ui: &Studio) {
    ui.global::<Dropdown>().invoke_close();
    ui.set_setup_install_vbcable(
        ui.get_cable_state() != crate::CableStatus::Ready || ui.get_missing_capture(),
    );
    ui.set_setup_install_eapo(false);
    ui.set_setup_stage("consent".into());
    ui.set_setup_status("".into());
    ui.set_setup_wizard_open(true);
}

#[cfg(windows)]
fn cable_wizard_callbacks(ui: &Studio, state: &Rc<RefCell<State>>) {
    let weak = ui.as_weak();
    let wizard_state = state.clone();
    ui.on_start_auto_setup(move || {
        let Some(ui) = weak.upgrade() else { return };
        if crate::isolated() {
            ui.set_setup_status(crate::ISOLATED_NOTICE.into());
            ui.set_setup_stage("error".into());
            return;
        }
        if !ui.get_setup_wizard_open() || ui.get_setup_stage() == "progress" {
            return;
        }
        let choices = crate::setup::SetupChoices {
            vbcable: ui.get_setup_install_vbcable(),
            eapo: ui.get_setup_install_eapo(),
        };
        if !choices.vbcable && !choices.eapo {
            return;
        }
        let music_device = wizard_state.borrow().config.music.device.clone();
        ui.set_setup_stage("progress".into());
        ui.set_setup_status("Comprobando los componentes seleccionados…".into());
        let weak = ui.as_weak();
        if let Err(error) = std::thread::Builder::new().spawn(move || {
            let device = if choices.eapo && music_device.is_empty() {
                crate::audio::default_output_name().unwrap_or_default()
            } else {
                music_device
            };
            let mut wizard = crate::setup::Wizard::new(crate::setup::RealBackend);
            let stage = wizard.start(choices, &device);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let text = match stage {
                    crate::setup::WizardStage::Failed(ref msg) => msg.as_str(),
                    _ => wizard.message.as_str(),
                };
                ui.set_setup_status(text.into());
                ui.set_setup_stage(stage.id().into());
                if stage == crate::setup::WizardStage::Done {
                    ui.invoke_setup_verified();
                }
            });
        }) {
            ui.set_setup_status(format!("No se pudo iniciar la comprobación: {error}").into());
            ui.set_setup_stage("error".into());
        }
    });
    let weak = ui.as_weak();
    let wizard_state = state.clone();
    ui.on_setup_verified(move || {
        let Some(ui) = weak.upgrade() else { return };
        if !ui.get_setup_wizard_open() || ui.get_setup_stage() != "done" {
            return;
        }
        let mut state = wizard_state.borrow_mut();
        state.config.setup.completed = true;
        state.config.setup.dismissed = false;
        state.config.setup.pending_post_reboot = false;
        state.touch();
        state.save(&ui);
        #[cfg(not(test))]
        state.refresh_devices(&ui);
    });
    let weak = ui.as_weak();
    let wizard_state = state.clone();
    ui.on_close_setup_wizard(move || {
        let Some(ui) = weak.upgrade() else { return };
        if !ui.get_setup_wizard_open() || ui.get_setup_stage() == "progress" {
            return;
        }
        let mut state = wizard_state.borrow_mut();
        if !state.config.setup.completed {
            state.config.setup.dismissed = true;
            state.touch();
            state.save(&ui);
        }
        ui.set_setup_wizard_open(false);
    });
    let weak = ui.as_weak();
    ui.on_open_setup_page(move |eapo| {
        if let Some(ui) = weak.upgrade() {
            if crate::isolated() {
                ui.set_setup_status(crate::ISOLATED_NOTICE.into());
                return;
            }
            let result = if eapo {
                music_ui::open(std::path::Path::new(crate::music::GUIDE))
            } else {
                crate::cable::open_official_page().is_ok()
            };
            if !result {
                ui.set_setup_status(
                    "Windows no pudo abrir el navegador. Visita la página oficial del componente."
                        .into(),
                );
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_open_setup_wizard(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_setup_wizard_open() {
                open_setup_wizard(&ui);
            }
        }
    });
}

fn attach(ui: &Studio, state: Rc<RefCell<State>>, timer: Rc<Timer>) {
    music_ui::attach(ui, &state);
    #[cfg(not(windows))]
    let _ = &timer;
    let (params, log_path) = {
        let s = state.borrow();
        (s.params.clone(), s.path.clone())
    };

    macro_rules! callback {
        ($setter:ident, |$state:ident, $ui:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let state = state.clone();
            ui.$setter(move |$($arg),*| {
                let Some($ui) = weak.upgrade() else { return; };
                let run = move |$state: &mut State, $ui: &Studio| $body;
                if let Ok(mut guard) = state.try_borrow_mut() {
                    run(&mut guard, &$ui);
                    return;
                }
                defer_state_callback($ui.as_weak(), state.clone(), run, 0);
            });
        }};
    }

    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_theme_changed(move |index| {
            if let Some(ui) = weak.upgrade() {
                queue_theme(&ui, &state, |pending| {
                    pending.theme = Some(index.max(0) as usize);
                });
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_variant_changed(move |index| {
            if let Some(ui) = weak.upgrade() {
                queue_theme(&ui, &state, |pending| {
                    pending.variant = Some(index.max(0) as usize);
                });
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_dropdown_picked(move |owner, index| {
            let Some(ui) = weak.upgrade() else { return };
            let index = index.max(0) as usize;
            // Un solo salto: queue_theme ya programa el Timer que aplica el tema.
            match owner {
                0 => queue_theme(&ui, &state, |p| p.theme = Some(index)),
                1 => queue_theme(&ui, &state, |p| p.variant = Some(index)),
                2 => queue_theme(&ui, &state, |p| p.accent = Some(index)),
                3..=5 => ui.invoke_device_changed(owner - 3, index as i32),
                6 | 7 => ui.invoke_select_preset(owner - 6, index as i32),
                8 => {
                    let kind = ui.get_manage_kind();
                    ui.invoke_select_preset(kind, index as i32);
                }
                9 | 10 => ui.invoke_music_action(owner - 9, index as i32, 0.0, "".into()),
                other => {
                    if let Ok(current) = state.try_borrow() {
                        crate::diagnostics::log(
                            &current.path,
                            &format!("Owner de desplegable desconocido: {other}"),
                        );
                    }
                }
            }
        });
    }
    // Salida única de los overlays: botón Volver, Esc y Alt+←.
    {
        let weak = ui.as_weak();
        ui.on_nav_back(move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_config_open() {
                ui.set_config_open(false);
            } else if ui.get_show_presets() {
                // El foco puede seguir dentro de la vista durante el despacho de la tecla.
                let weak = ui.as_weak();
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.set_show_presets(false);
                        ui.global::<Navigation>().set_view(0);
                    }
                });
                return;
            }
            ui.global::<Navigation>().set_view(0);
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<Navigation>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_nav_back();
            }
        });
    }
    // Única conexión del callback global del dropdown con la cola de mensajes.
    {
        let weak = ui.as_weak();
        ui.global::<Dropdown>().on_picked(move |owner, index| {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_dropdown_picked(owner, index);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_accent_changed(move |index| {
            if let Some(ui) = weak.upgrade() {
                queue_theme(&ui, &state, |pending| {
                    pending.accent = Some(index.max(0) as usize);
                });
            }
        });
    }

    callback!(on_test_cyber, |state, ui| {
        let now = Instant::now();
        state.preview_until = Some(now + Duration::from_millis(600));
        state.glitch_until = Some(now + Duration::from_millis(140));
        ui.set_clipped(true);
        ui.set_rgb_split(true);
    });

    callback!(on_denoise_changed, |state, ui, value| {
        let value = value.clamp(0.0, 100.0);
        state.config.dsp.denoise_strength = value / 100.0;
        state
            .params
            .denoise_strength
            .store(state.config.dsp.denoise_strength.to_bits(), Relaxed);
        ui.set_denoise_percent(value);
        state.mark_preset_modified(ui, crate::presets::Kind::Mic);
        state.touch();
    });
    callback!(on_dynamics_changed, |state, ui, index, value| {
        let dsp = &mut state.config.dsp;
        let field = match index {
            0 => &mut dsp.threshold,
            1 => &mut dsp.ratio,
            2 => &mut dsp.attack,
            3 => &mut dsp.release,
            _ => return,
        };
        *field = value;
        dsp::sanitize(dsp);
        state.params.set_compressor(
            index as usize,
            [dsp.threshold, dsp.ratio, dsp.attack, dsp.release][index as usize],
        );
        ui.get_dynamics().set_row_data(
            index as usize,
            [dsp.threshold, dsp.ratio, dsp.attack, dsp.release][index as usize],
        );
        state.mark_preset_modified(ui, crate::presets::Kind::Mic);
        state.touch();
    });
    callback!(on_select_preset, |state, ui, kind, index| {
        state.choose_preset(ui, kind, index);
    });
    callback!(on_manage_preset, |state, ui, kind| {
        ui.set_manage_kind(kind);
        state.sync_manage_eq(ui);
        ui.set_manage_name("".into());
        ui.set_manage_message("".into());
        ui.set_manage_pending(0);
        state.refresh_presets(ui);
        ui.set_show_presets(true);
        ui.global::<Navigation>().set_view(2);
    });
    callback!(on_preset_action, |state, ui, action, confirmed| {
        ui.set_manage_pending(0);
        ui.set_manage_message("".into());
        match state.preset_action(ui, action, confirmed) {
            Ok(()) if ui.get_manage_pending() == 0 => {
                ui.set_manage_message("Operación completada.".into())
            }
            Ok(()) => {}
            Err(error) => ui.set_manage_message(error.into()),
        }
    });
    callback!(on_extra_changed, |state, ui, index, value| {
        state.edit_extra(ui, index, value);
    });
    callback!(on_gain_changed, |state, ui, value| {
        state.config.dsp.gain = value.clamp(0.0, 20.0);
        state.params.set_gain(state.config.dsp.gain);
        ui.set_gain(state.config.dsp.gain);
        ui.set_gain_text(format!("+{:.1} dB", state.config.dsp.gain).into());
        let label = if ui.get_theme_index() == 1 {
            "OVERCLOCK"
        } else {
            "GAIN"
        };
        state.feedback(format!("> {label}: {:+.1} dB", state.config.dsp.gain));
        state.mark_preset_modified(ui, crate::presets::Kind::Mic);
        state.touch();
    });

    callback!(on_gate_changed, |state, ui, value| {
        let settings = &mut state.config.dsp;
        let hysteresis = settings.gate_open - settings.gate_close;
        settings.gate_open = value.clamp(-85.0, -5.0);
        settings.gate_close = (settings.gate_open - hysteresis).max(-95.0);
        state
            .params
            .set_gate_window(settings.gate_open, settings.gate_close);
        ui.set_gate_threshold(settings.gate_open);
        ui.get_mic_extra().set_row_data(1, settings.gate_close);
        let label = if ui.get_theme_index() == 1 {
            "FIREWALL"
        } else {
            "GATE"
        };
        let threshold = settings.gate_open;
        state.feedback(format!("> {label}: {threshold:.0} dB"));
        state.mark_preset_modified(ui, crate::presets::Kind::Mic);
        state.touch();
    });

    callback!(on_band_changed, |state, ui, index, value| {
        if let Some(band) = state.config.dsp.eq_gain.get_mut(index as usize) {
            *band = value.clamp(-12.0, 12.0);
            state.params.set_band(index as usize, *band);
            let values = ui.get_band_values();
            slint::Model::set_row_data(&values, index as usize, *band);
            show_eq_curve(ui, &state.config.dsp);
            let label = if ui.get_theme_index() == 1 {
                ["BASS", "LOW", "MID", "PRES", "HIGH"][index as usize]
            } else {
                "EQ"
            };
            state.feedback(format!(
                "> {label} {:.0} Hz: {value:+.1} dB",
                state.config.dsp.eq_hz[index as usize]
            ));
            state.mark_preset_modified(ui, crate::presets::Kind::Eq);
            state.touch();
        }
    });

    callback!(on_eq_flat, |state, ui| {
        if state.config.dsp.eq_gain.iter().any(|gain| *gain != 0.0) {
            state.config.dsp.eq_gain = [0.0; 5];
            for (index, gain) in state.config.dsp.eq_gain.into_iter().enumerate() {
                state.params.set_band(index, gain);
            }
            ui.set_band_values(model(state.config.dsp.eq_gain.to_vec()));
            show_eq_curve(ui, &state.config.dsp);
            state.feedback("> EQ: curva plana".into());
            state.mark_preset_modified(ui, crate::presets::Kind::Eq);
            state.touch();
        }
    });

    callback!(on_stage_changed, |state, ui, index, value| {
        if let Some(enabled) = state.config.dsp.enabled.get_mut(index as usize) {
            *enabled = value;
            state.params.set_stage(index as usize, value);
            eq_display(ui, &state.config.dsp);
            state.touch();
        }
    });
    callback!(on_device_changed, |state, ui, group, index| {
        state.change_device(ui, group, index);
    });
    #[cfg(windows)]
    {
        callback!(on_refresh_devices, |state, ui| {
            state.refresh_devices(ui);
            music_ui::reactivate_state(ui, state);
        });
        callback!(on_devices_enumerated, |state, ui| {
            if let Some((generation, previous_output, scan)) = state.device_scan.take() {
                if let Ok(report) = scan.try_recv() {
                    state.apply_scanned_devices(ui, generation, &previous_output, report);
                } else {
                    ui.set_refreshing_devices(false);
                }
            }
        });
        callback!(on_open_sound, |_state, ui| {
            if let Err(error) = crate::cable::open_sound() {
                ui.set_status(error.into());
            }
        });
        callback!(on_copy_cable_report, |state, ui| {
            let result = native::copy_text(&state.cable_report);
            ui.set_status(match result {
                Ok(()) => "Diagnóstico copiado.".into(),
                Err(error) => format!("No se pudo copiar el diagnóstico. {error}").into(),
            });
        });
        cable_wizard_callbacks(ui, &state);
    }
    callback!(on_change_output_filter, |state, ui, all| {
        ui.set_show_all_outputs(all);
        state.show_outputs(ui);
    });
    callback!(on_change_config_open, |state, ui, enabled| {
        state.config.config_open = enabled;
        ui.set_config_open(enabled);
        ui.global::<Navigation>()
            .set_view(if enabled { 1 } else { 0 });
        state.touch();
    });
    callback!(on_change_close_to_tray, |state, ui, enabled| {
        state.config.close_to_tray = enabled;
        ui.set_close_to_tray(enabled);
        state.touch();
    });
    #[cfg(windows)]
    callback!(on_change_tray, |state, ui, enabled| {
        state.config.minimize_to_tray = enabled;
        ui.set_minimize_to_tray(enabled);
        state.touch();
    });
    #[cfg(windows)]
    callback!(on_change_hotkey, |state, ui, enabled| {
        if state
            .desktop
            .as_mut()
            .is_some_and(|desktop| desktop.set_hotkey(enabled).is_ok())
        {
            state.config.mute_hotkey = enabled;
            ui.set_mute_hotkey(enabled);
            state.touch();
        } else {
            ui.set_mute_hotkey(!enabled);
            ui.set_status("No se pudo modificar el atajo Ctrl+Mayús+M.".into());
        }
    });
    callback!(on_change_auto_start, |state, ui, enabled| {
        state.config.auto_start_audio = enabled;
        ui.set_auto_start_audio(enabled);
        state.touch();
    });
    #[cfg(all(windows, not(test)))]
    callback!(on_change_start_with_windows, |state, ui, enabled| {
        match crate::diagnostics::set_autostart(enabled) {
            Ok(()) => {
                state.config.start_with_windows = enabled;
                ui.set_start_with_windows(enabled);
                state.touch();
            }
            Err(error) => {
                ui.set_start_with_windows(state.config.start_with_windows);
                ui.set_status(
                    format!("No se pudo configurar el inicio con Windows. {error}").into(),
                );
            }
        }
    });
    #[cfg(all(windows, test))]
    callback!(on_change_start_with_windows, |state, ui, enabled| {
        state.config.start_with_windows = enabled;
        ui.set_start_with_windows(enabled);
        state.touch();
    });
    callback!(on_toggle_engine, |state, ui| {
        state.toggle_engine(ui);
    });
    #[cfg(windows)]
    callback!(on_probe_output, |state, ui| {
        state.probe_output(ui);
    });
    #[cfg(windows)]
    callback!(on_repair, |state, ui| {
        state.repair(ui);
    });
    #[cfg(not(windows))]
    {
        let _ = &ui;
        let _ = &state;
        ui.on_probe_output(|| {});
        ui.on_repair(|| {});
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let params = params.clone();
        let log_path = log_path.clone();
        ui.on_toggle_mute(move || {
            let Some(ui) = weak.upgrade() else { return };
            let target = !params.mute.load(Relaxed);
            apply_mute(&ui, &state, &params, &log_path, target, "boton");
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let params = params.clone();
        let log_path = log_path.clone();
        ui.on_set_muted(move |muted, source| {
            let Some(ui) = weak.upgrade() else { return };
            apply_mute(&ui, &state, &params, &log_path, muted, source.as_str());
        });
    }
    {
        let weak = ui.as_weak();
        let log_path = log_path.clone();
        ui.on_request_quit(move || {
            crate::diagnostics::log(
                &log_path,
                "request_quit: entrada desde bandeja -> quit_event_loop",
            );
            crate::diagnostics::mark_exiting();
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
            let _ = slint::quit_event_loop();
        });
    }
    callback!(on_toggle_monitor, |state, ui| {
        if state.config.audio.monitor_device.is_empty() {
            ui.set_monitor(false);
            ui.set_status("Selecciona tus audífonos para activar Escucharme.".into());
        } else {
            let monitor = !ui.get_monitor();
            state.params.monitor.store(monitor, Relaxed);
            ui.set_monitor(monitor);
        }
    });
    let weak = ui.as_weak();
    let install_log = state.borrow().path.clone();
    ui.on_open_guide(move || {
        let Some(ui) = weak.upgrade() else { return };
        if crate::isolated() {
            ui.set_status(crate::ISOLATED_NOTICE.into());
            return;
        }
        #[cfg(windows)]
        {
            if !crate::cable::CABLE_INSTALL_ENABLED {
                ui.set_status(crate::cable::MANUAL_SETUP.into());
                if let Err(error) = crate::cable::open_official_page() {
                    ui.set_status(format!("{error} {}", crate::cable::MANUAL_SETUP).into());
                }
                return;
            }
            if ui.get_installing_cable() {
                return;
            }
            let Some(lease) = crate::cable::SetupLease::acquire() else {
                ui.set_status("Ya hay una operación de VB-CABLE en curso.".into());
                return;
            };
            {
                use windows::{
                    core::w,
                    Win32::UI::WindowsAndMessaging::{
                        MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
                    },
                };
                let reply = unsafe {
                    MessageBoxW(
                        None,
                        w!("Se descargará el paquete oficial de VB-CABLE desde vb-audio.com, se verificará su firma y su SHA-256, y Windows pedirá permiso de administrador para instalar el controlador. Puede requerir reiniciar. ¿Continuar?"),
                        w!("MicForge"),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                    )
                };
                if reply != IDYES {
                    return;
                }
            }
            ui.set_installing_cable(true);
            ui.set_status("Instalando VB-CABLE…".into());
            let weak = ui.as_weak();
            let install_log = install_log.clone();
            let spawn = std::thread::Builder::new()
                .name("vbcable-setup".into())
                .spawn(move || {
                    let _lease = lease;
                    let result = crate::cable::install_with_status(|message| {
                        if message == crate::cable::OFFLINE_SIGNATURE_NOTICE {
                            crate::diagnostics::log(&install_log, message);
                        }
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.set_status(message.into());
                            ui.set_install_step(message.into());
                        });
                    });
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_installing_cable(false);
                        ui.set_show_reboot(false);
                        ui.invoke_refresh_devices();
                        match result {
                            Ok(()) => ui.set_status(
                                "CABLE Input detectado. Configura la ruta de audio.".into(),
                            ),
                            Err(error) if error.starts_with(crate::cable::REBOOT_REQUIRED) => {
                                ui.set_show_reboot(true);
                                ui.set_status(
                                    "Reinicia Windows para completar: pulsa «Reiniciar ahora»."
                                        .into(),
                                );
                            }
                            Err(error) => ui.set_status(error.into()),
                        }
                    });
                });
            if let Err(error) = spawn {
                ui.set_installing_cable(false);
                ui.set_status(format!("No se inició la instalación: {error}").into());
            }
        }
        #[cfg(not(windows))]
        if audio::open_guide().is_err() {
            ui.set_status(format!("Abre {} en tu navegador.", audio::GUIDE).into());
        }
    });
    let weak = ui.as_weak();
    ui.on_close_install(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_installing_cable(false);
            ui.set_status("Instalación cerrada.".into());
        }
    });
    let weak = ui.as_weak();
    let reboot_state = state.clone();
    ui.on_reboot_now(move || {
        let Some(ui) = weak.upgrade() else { return };
        if crate::isolated() {
            ui.set_status(crate::ISOLATED_NOTICE.into());
            return;
        }
        use windows::{
            core::w,
            Win32::UI::WindowsAndMessaging::{
                MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
            },
        };
        let reply = unsafe {
            MessageBoxW(
                None,
                w!("Windows se reiniciará en 10 segundos. ¿Reiniciar ahora?"),
                w!("MicForge"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            )
        };
        if reply != IDYES {
            return;
        }
        let Ok(mut state) = reboot_state.try_borrow_mut() else {
            return;
        };
        if state.dirty.is_some() {
            if !state.writable {
                ui.set_status(
                    "No se pudo guardar la configuración. No se reinició Windows.".into(),
                );
                return;
            }
            if let Err(error) = config::save(&state.path, &state.config) {
                ui.set_status(format!("No se reinició Windows: {error}").into());
                return;
            }
            state.dirty = None;
        }
        drop(state);
        ui.set_status("Reiniciando Windows…".into());
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let result = crate::cable::reboot_now();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if let Err(error) = result {
                    ui.set_status(error.into());
                }
            });
        });
    });
    let weak = ui.as_weak();
    ui.on_uninstall_cable(move || {
        let Some(ui) = weak.upgrade() else { return };
        if crate::isolated() {
            ui.set_status(crate::ISOLATED_NOTICE.into());
            return;
        }
        if !crate::cable::CABLE_INSTALL_ENABLED {
            ui.set_status(crate::cable::MANUAL_SETUP.into());
            if let Err(error) = crate::cable::open_official_page() {
                ui.set_status(format!("{error} {}", crate::cable::MANUAL_SETUP).into());
            }
            return;
        }
        {
            use windows::{
                core::w,
                Win32::UI::WindowsAndMessaging::{
                    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
                },
            };
            let reply = unsafe {
                MessageBoxW(
                    None,
                    w!("VB-CABLE se quitará de Windows. ¿Continuar?"),
                    w!("MicForge"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                )
            };
            if reply != IDYES {
                return;
            }
        }
        let weak = ui.as_weak();
        let Some(lease) = crate::cable::SetupLease::acquire() else {
            ui.set_status("Ya hay una operación de VB-CABLE en curso.".into());
            return;
        };
        std::thread::spawn(move || {
            let _lease = lease;
            let result = crate::cable::uninstall();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_status(match result {
                    Ok(()) => "Desinstalación iniciada; reinicia Windows para aplicarla.".into(),
                    Err(error) => error.into(),
                });
                ui.invoke_refresh_devices();
            });
        });
    });
    #[cfg(windows)]
    {
        let weak = ui.as_weak();
        let measurement_state = state.clone();
        ui.on_measure(move || {
            use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
            let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
            let bytes = std::mem::size_of_val(&counters) as u32;
            counters.cb = bytes;
            let ok = unsafe {
                K32GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                    bytes,
                )
            };
            if let Some(ui) = weak.upgrade() {
                let ram = if ok.as_bool() {
                    format!(
                        "WS {:.2} · Private {:.2} MiB",
                        counters.WorkingSetSize as f64 / 1048576.0,
                        counters.PrivateUsage as f64 / 1048576.0
                    )
                } else {
                    "Contadores no disponibles".into()
                };
                let queues = measurement_state
                    .try_borrow()
                    .ok()
                    .and_then(|state| state.engine.as_ref().map(audio::Engine::queue_diagnostics))
                    .unwrap_or_default();
                ui.set_diagnostics(format!("{ram}{queues}").into());
            }
        });
    }
    #[cfg(windows)]
    {
        let state = state.clone();
        let weak = ui.as_weak();
        let params = params.clone();
        ui.on_taskbar_created(move || {
            let muted = params.mute.load(Relaxed);
            let recover = match state.try_borrow_mut() {
                Ok(mut state) => state
                    .desktop
                    .as_mut()
                    .is_none_or(|desktop| desktop.recover_tray(muted)),
                Err(_) => return,
            };
            if !recover {
                if let Some(ui) = weak.upgrade() {
                    native::restore_ui(&ui);
                }
            }
        });
    }
    #[cfg(windows)]
    {
        let restore_state = state.clone();
        let restore_timer = Rc::downgrade(&timer);
        let restore_ui = ui.as_weak();
        ui.on_restore_tray(move || {
            let Ok(mut state) = restore_state.try_borrow_mut() else {
                return;
            };
            state.hidden_to_tray = false;
            if let Some(desktop) = state.desktop.as_mut() {
                let _ = desktop.set_tray(false);
            }
            if let Some(timer) = restore_timer.upgrade() {
                if !timer.running() {
                    timer.restart();
                    if let Some(ui) = restore_ui.upgrade() {
                        invalidate_restored_window(&ui);
                    }
                }
            }
        });
        let close_state = state.clone();
        let visual_timer = Rc::downgrade(&timer);
        let weak = ui.as_weak();
        let close_log = log_path.clone();
        ui.window().on_close_requested(move || {
            let close_to_tray = close_state
                .try_borrow()
                .is_ok_and(|state| state.config.close_to_tray);
            crate::diagnostics::log(
                &close_log,
                &format!("close_requested: entrada (close_to_tray={close_to_tray})"),
            );
            let hidden = close_to_tray
                && match close_state.try_borrow_mut() {
                    Ok(mut state) => state.desktop.as_mut().is_some_and(|desktop| {
                        let ok = desktop.set_tray(true).is_ok();
                        if ok {
                            desktop.notify_tray_active_once();
                        }
                        ok
                    }),
                    Err(_) => false,
                };
            if hidden {
                if let Ok(mut state) = close_state.try_borrow_mut() {
                    state.hidden_to_tray = true;
                    state.minimized = true;
                }
                if let Some(ui) = weak.upgrade() {
                    ui.set_status(
                        "MicForge sigue ejecutándose en la bandeja del sistema. Usa «Salir» en el icono para cerrarlo."
                            .into(),
                    );
                    let _ = save_nonblocking(&close_state, &ui, &close_log);
                }
                if let Some(timer) = visual_timer.upgrade() {
                    timer.stop();
                }
                crate::diagnostics::log(&close_log, "close_requested: salida -> oculto en bandeja");
            } else if close_to_tray {
                if let Some(ui) = weak.upgrade() {
                    ui.set_status(
                        "No se pudo mostrar el icono de bandeja. MicForge sigue abierto.".into(),
                    );
                }
                crate::diagnostics::log(
                    &close_log,
                    "close_requested: salida -> fallo al crear bandeja, ventana permanece visible",
                );
                return slint::CloseRequestResponse::KeepWindowShown;
            } else {
                crate::diagnostics::log(&close_log, "close_requested: quit_event_loop");
                crate::diagnostics::mark_exiting();
                if let Some(ui) = weak.upgrade() {
                    let _ = ui.hide();
                }
                let _ = slint::quit_event_loop();
                crate::diagnostics::log(&close_log, "close_requested: salida -> HideWindow");
            }
            slint::CloseRequestResponse::HideWindow
        });
    }
}

fn invalidate_restored_window(ui: &Studio) {
    ui.set_repaint_window(!ui.get_repaint_window());
    ui.window().request_redraw();
}

pub fn run(
    path: PathBuf,
    minimized_start: bool,
    autostart: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let backend = i_slint_backend_winit::Backend::builder()
        .with_renderer_name("software")
        .with_window_attributes_hook(|attributes| {
            if cfg!(windows) {
                // Slint 1.13 enables native transparency even for opaque Window backgrounds.
                attributes.with_transparent(false)
            } else {
                attributes
            }
        })
        .build()?;
    slint::platform::set_platform(Box::new(backend))?;
    let ui = Studio::new()?;
    #[cfg(windows)]
    {
        use windows::{
            Win32::Foundation::RECT,
            Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA},
        };
        let mut area = RECT::default();
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut area as *mut RECT).cast()),
                windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        let scale = ui
            .window()
            .with_winit_window(|w| w.scale_factor())
            .unwrap_or(1.0) as f32;
        let design_w = 960.0f32 * scale;
        let design_h = 620.0f32 * scale;
        let limit_w = (area.right - area.left) as f32 * 0.9;
        let limit_h = (area.bottom - area.top) as f32 * 0.9;
        let width = design_w.min(limit_w).max(820.0) as u32;
        let height = design_h.min(limit_h).max(540.0) as u32;
        ui.window()
            .set_size(slint::PhysicalSize::new(width, height));
    }
    let (mut config, warning) = match config::load(&path) {
        Ok(config) => (config, None),
        Err(error) => (
            config::Config::default(),
            Some(format!(
                "config.toml no se pudo cargar. Se conserva el archivo. {error}"
            )),
        ),
    };
    let (presets, preset_warning, presets_writable) =
        match crate::presets::Store::load_or_recover(&path.with_file_name("presets.toml")) {
            Ok((store, warning)) => (store, warning, true),
            Err(error) => (
                crate::presets::Store::default(),
                Some(format!(
                "Se conservó presets.toml. Solo están disponibles los presets de fábrica. {error}"
            )),
                false,
            ),
        };
    presets.reconcile(crate::presets::Kind::Eq, &mut config.eq_preset);
    presets.reconcile(crate::presets::Kind::Mic, &mut config.mic_preset);
    theme::normalize(&mut config);
    dsp::sanitize(&mut config.dsp);
    ui.set_denoise_percent(config.dsp.denoise_strength * 100.0);
    show_dynamics(&ui, &config.dsp);
    ui.set_config_open(config.config_open);
    let root = path.parent().unwrap_or_else(|| Path::new("."));
    let assets = if root.join("assets").is_dir() {
        root.to_path_buf()
    } else {
        std::env::current_exe()
            .ok()
            .and_then(|exe| {
                exe.ancestors()
                    .skip(1)
                    .find(|p| p.join("assets").is_dir())
                    .map(Path::to_path_buf)
            })
            .unwrap_or_else(|| root.to_path_buf())
    };
    let params = Arc::new(dsp::Parameters::new(&config.dsp));
    theme::apply(&ui, &config, &assets, true);
    baseline(&ui);
    let bands = Rc::new(slint::VecModel::from(config.dsp.eq_gain.to_vec()));
    ui.set_band_values(slint::ModelRc::from(bands.clone()));
    eq_display(&ui, &config.dsp);
    let boot = if config.theme == 1 {
        Some(Instant::now())
    } else {
        None
    };
    let log_path = path.clone();
    let desktop = {
        #[cfg(windows)]
        {
            native::Desktop::new(&ui, params.clone(), path.clone()).ok()
        }
    };
    let state = Rc::new(RefCell::new(State {
        config,
        presets,
        presets_writable,
        path,
        assets,
        params,
        devices: audio::Devices::default(),
        #[cfg(windows)]
        device_scan: None,
        #[cfg(windows)]
        scan_generation: 0,
        #[cfg(windows)]
        cable_report: String::new(),
        dirty: None,
        writable: warning.is_none(),
        music_dirty: false,
        boot,
        feedback: None,
        minimized: false,
        clip_until: None,
        glitch_until: None,
        preview_until: None,
        pending: PendingTheme::default(),
        #[cfg(windows)]
        engine: None,
        #[cfg(windows)]
        probe_levels: None,
        #[cfg(windows)]
        reconnect_at: None,
        #[cfg(windows)]
        retry_step: 0,
        #[cfg(windows)]
        desktop,
        #[cfg(windows)]
        hidden_to_tray: false,
        #[cfg(windows)]
        scope: Scope::new(),
    }));
    #[cfg(windows)]
    {
        // Arranque asíncrono (F6): la ventana aparece ya con el estado de
        // detección; el escaneo llega por el canal existente.
        state.borrow_mut().refresh_devices(&ui);
    }
    #[cfg(not(windows))]
    ui.set_status("Vista de interfaz. WASAPI y VB-CABLE requieren Windows.".into());
    let start_with_windows = state.borrow().config.start_with_windows;
    ui.set_start_with_windows(start_with_windows);
    #[cfg(windows)]
    if let Err(error) = crate::diagnostics::set_autostart(start_with_windows) {
        crate::diagnostics::log(&state.borrow().path, &error.to_string());
        ui.set_start_with_windows(false);
        ui.set_status(format!("No se pudo sincronizar el inicio con Windows. {error}").into());
    }
    ui.set_auto_start_audio(state.borrow().config.auto_start_audio);
    #[cfg(windows)]
    if ui.get_auto_start_audio() {
        let mut state = state.borrow_mut();
        if state.start_engine(&ui, true) {
            // One short real test on the very first launch; never continuous.
            if !state.config.audio.first_probe_done {
                state.config.audio.first_probe_done = true;
                state.touch();
                state.probe_output(&ui);
            }
        } else {
            state.schedule_retry(&ui, Instant::now());
        }
    }
    if let Some(warning) = warning {
        ui.set_status(warning.into());
    }

    state.borrow().refresh_presets(&ui);
    state.borrow().show_extra(&ui);
    if let Some(warning) = preset_warning {
        ui.set_manage_warning(warning.clone().into());
        ui.set_status(warning.into());
    }

    let timer = Rc::new(Timer::default());
    attach(&ui, state.clone(), timer.clone());

    let resume = Rc::downgrade(&timer);
    let refresh = ui.as_weak();
    let music_state = state.clone();
    let mut activated = minimized_start;
    ui.window().on_winit_window_event(move |window, event| {
        if matches!(
            event,
            i_slint_backend_winit::winit::event::WindowEvent::Focused(true)
        ) && std::mem::replace(&mut activated, true)
        {
            let weak = refresh.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(ui) = weak.upgrade() {
                    ui.invoke_refresh_devices();
                }
            });
        }
        if matches!(
            event,
            i_slint_backend_winit::winit::event::WindowEvent::Focused(true)
        ) {
            let weak = refresh.clone();
            let state = music_state.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(ui) = weak.upgrade() {
                    music_ui::reactivate(&ui, &state);
                }
            });
        }
        if let Some(timer) = resume.upgrade() {
            if !timer.running()
                && window.is_visible()
                && window
                    .with_winit_window(|w| w.is_minimized() == Some(false))
                    .unwrap_or(false)
            {
                timer.restart();
                let weak = refresh.clone();
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(ui) = weak.upgrade() {
                        invalidate_restored_window(&ui);
                    }
                });
            }
        }
        i_slint_backend_winit::EventResult::Propagate
    });
    #[cfg(windows)]
    {
        ui.set_minimize_to_tray(state.borrow().config.minimize_to_tray);
        if state.borrow().config.mute_hotkey {
            ui.invoke_change_hotkey(true);
        }
        ui.set_close_to_tray(state.borrow().config.close_to_tray);
    }
    let cadence = Rc::downgrade(&timer);
    let weak = ui.as_weak();
    let timer_state = state.clone();
    let origin = Instant::now();
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        if let Some(ui) = weak.upgrade() {
            apply_pending(&ui, &timer_state);
            let view = if ui.get_config_open() {
                1
            } else if ui.get_show_presets() {
                2
            } else {
                0
            };
            ui.global::<Navigation>().set_view(view);
            if ui.global::<Dropdown>().get_open() {
                ui.global::<Dropdown>().set_scrim_armed(true);
            }
            let Ok(mut state) = timer_state.try_borrow_mut() else {
                return;
            };
            state.frame(&ui, origin);
            if let Some(timer) = cadence.upgrade() {
                if state.minimized {
                    state.save(&ui);
                    timer.stop();
                } else {
                    let animating = state.boot.is_some()
                        || state.feedback.is_some()
                        || state.preview_until.is_some()
                        || state.clip_until.is_some()
                        || state.glitch_until.is_some();
                    let interval = Duration::from_millis(if ui.get_running() || animating {
                        33
                    } else if ui.get_theme_index() == 1 {
                        67
                    } else {
                        100
                    });
                    if timer.interval() != interval {
                        timer.set_interval(interval);
                    }
                }
                if ui.get_installing_cable() {
                    let shift = (ui.get_install_shift() + 0.035) % 1.0;
                    ui.set_install_shift(shift);
                }
            }
        }
    });

    #[cfg(windows)]
    let _health = {
        let timer = Timer::default();
        let weak = ui.as_weak();
        let state = state.clone();
        timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
            if let Some(ui) = weak.upgrade() {
                if let Ok(mut state) = state.try_borrow_mut() {
                    state.check_engine(&ui);
                }
            }
        });
        timer
    };
    #[cfg(windows)]
    let result = {
        let hidden = {
            let mut state = state.borrow_mut();
            let hidden = minimized_start
                && (autostart || state.config.minimize_to_tray)
                && state
                    .desktop
                    .as_mut()
                    .is_some_and(|desktop| desktop.set_tray(true).is_ok());
            state.hidden_to_tray = hidden;
            state.minimized = hidden;
            hidden
        };
        if hidden {
            timer.stop();
        } else {
            if minimized_start {
                ui.window()
                    .with_winit_window(|window| window.set_minimized(true));
            }
            ui.show()?;
            if minimized_start {
                ui.window()
                    .with_winit_window(|window| window.set_minimized(true));
            }
        }
        let loop_result = slint::run_event_loop_until_quit();
        crate::diagnostics::log(&log_path, "run: run_event_loop_until_quit regresó");
        loop_result
    };
    #[cfg(not(windows))]
    let result = {
        let _ = (minimized_start, autostart);
        ui.run()
    };
    #[cfg(windows)]
    perform_shutdown(&ui, &state, &log_path, Duration::from_secs(2));
    #[cfg(not(windows))]
    let _ = save_nonblocking(&state, &ui, &log_path);
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, PlatformError, WindowAdapter};
    use slint::{PhysicalSize, Rgb8Pixel};

    struct Headless(Rc<MinimalSoftwareWindow>);

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn cyberpunk_styles_render_with_signal_at_supported_scales() {
        use slint::platform::WindowEvent;
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        let mut settings = config::Config {
            theme: 1,
            ..config::Config::default()
        };
        settings.dsp.eq_gain = [3.0, -1.5, 1.0, 4.5, 2.5];
        settings.dsp.gain = 14.4;
        settings.dsp.gate_open = -57.0;
        ui.set_band_values(model(settings.dsp.eq_gain.to_vec()));
        ui.set_dynamics(model(vec![-16.0, 3.0, 8.0, 120.0]));
        ui.set_mic_extra(slint::ModelRc::from([80.0, -62.0, 2.0, -1.0]));
        ui.set_output_valid(true);
        ui.set_running(true);
        ui.set_latency("Est. ≈38 ms".into());
        eq_display(&ui, &settings.dsp);
        ui.show().unwrap();
        let mut wave = Scope::new();
        for (w, h, scale) in [(960, 720, 1.0), (1280, 800, 1.0)].into_iter().chain(
            [(820u32, 480u32), (960, 690), (1366, 768)]
                .into_iter()
                .flat_map(|(w, h)| {
                    [1.0_f32, 1.25, 1.5, 2.0]
                        .into_iter()
                        .map(move |scale| (w, h, scale))
                }),
        ) {
            ui.window().dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            let size = PhysicalSize::new(
                (w as f32 * scale).round() as u32,
                (h as f32 * scale).round() as u32,
            );
            window.set_size(size);
            let mut signatures = [0u64; 2];
            let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
            for (variant, signature) in signatures.iter_mut().enumerate() {
                settings.variant = variant;
                theme::apply(&ui, &settings, Path::new("."), true);
                wave.trails = [[0.41; 96], [0.55; 96], [0.45; 96]];
                wave.scope_tick = 0;
                render_signal(
                    &ui,
                    dsp::Snapshot {
                        input_db: -16.5,
                        output_db: -10.0,
                        reduction_db: 2.0,
                        open: true,
                        clipped: false,
                        wave: std::array::from_fn(|i| (i as f32 * 0.042).sin() * 0.12),
                    },
                    &mut wave,
                );
                ui.set_cyber_cursor(true);
                slint::platform::update_timers_and_animations();
                assert!(window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, size.width as usize);
                }));
                for pixel in &pixels {
                    *signature = signature.wrapping_mul(31).wrapping_add(
                        u64::from(pixel.r) ^ (u64::from(pixel.g) << 8) ^ (u64::from(pixel.b) << 16),
                    );
                }
                if scale == 1.0 && [720, 800].contains(&h) {
                    if let Some(dir) = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR") {
                        use std::io::Write as _;
                        let name = if variant == 0 {
                            "night-city"
                        } else {
                            "edgerunners"
                        };
                        let file = std::fs::File::create(
                            PathBuf::from(dir).join(format!("{name}-{w}x{h}.ppm")),
                        )
                        .unwrap();
                        let mut file = std::io::BufWriter::new(file);
                        writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                        for Rgb8Pixel { r, g, b } in &pixels {
                            file.write_all(&[*r, *g, *b]).unwrap();
                        }
                    }
                }
            }
            assert_ne!(signatures[0], signatures[1], "{w}×{h} a {scale}");
            assert!(signatures.iter().all(|&signature| signature != 0));
        }
        ui.hide().unwrap();
    }

    #[test]
    fn software_renderer_draws_all_themes() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        let size = PhysicalSize::new(960, 720);
        window.set_size(size);
        ui.show().unwrap();
        ui.set_status("Vista de prueba del renderer por software.".into());
        ui.set_output_valid(true);
        ui.set_inputs(strings(["Micrófono USB"]));
        ui.set_cables(strings(["CABLE Input (VB-Audio)"]));
        ui.set_headphones(strings(["Sin monitor", "Audífonos"]));
        let mut settings = config::Config::default();
        let mut signatures = std::collections::HashSet::new();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        settings.dsp.eq_gain = [3.5, -2.0, 1.0, 4.5, 2.0];
        settings.dsp.gain = 12.0;
        settings.dsp.gate_open = -42.0;
        ui.set_denoise_percent(42.0);
        ui.set_running(true);
        ui.set_latency("Est. ≈38 ms".into());
        let bands = Rc::new(slint::VecModel::from(settings.dsp.eq_gain.to_vec()));
        ui.set_band_values(slint::ModelRc::from(bands));
        let presets = crate::presets::Store::default();
        let names = |kind| {
            let entries = presets.entries(kind);
            strings(
                std::iter::once("Personalizado")
                    .chain(entries.iter().map(crate::presets::Preset::name)),
            )
        };
        ui.set_eq_presets(names(crate::presets::Kind::Eq));
        ui.set_mic_presets(names(crate::presets::Kind::Mic));
        ui.set_mic_extra(slint::ModelRc::from([80.0, -45.0, 2.0, -1.0]));
        ui.set_manage_writable(true);
        show_dynamics(&ui, &settings.dsp);
        let mut scope = Scope::new();
        for size in [PhysicalSize::new(960, 720), PhysicalSize::new(1280, 800)] {
            window.set_size(size);
            let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
            for (theme_id, variants) in [2, 2, 3].into_iter().enumerate() {
                for variant in 0..variants {
                    settings.theme = theme_id;
                    settings.variant = variant;
                    let accents: &[usize] = if theme_id == 0 { &[0, 1, 2] } else { &[0] };
                    for &accent in accents {
                        settings.accent = accent;
                        theme::apply(&ui, &settings, assets, true);
                        eq_display(&ui, &settings.dsp);
                        assert_eq!(ui.get_variant_index(), variant as i32);

                        for muted in [false, true] {
                            ui.set_muted(muted);
                            ui.set_eq_preset_status(if muted { "Modificado" } else { "" }.into());
                            assert_eq!(ui.get_preset_modified(), muted);
                            let sample = dsp::Snapshot {
                                input_db: -16.5,
                                output_db: -11.0,
                                reduction_db: 2.5,
                                open: true,
                                clipped: theme_id == 1 && muted,
                                wave: std::array::from_fn(|i| 0.35 * (i as f32 * 0.08).sin()),
                            };
                            ui.set_clipped(sample.clipped);
                            scope.scope_tick = 0;
                            render_signal(&ui, sample, &mut scope);
                            if theme_id == 2 {
                                assert_eq!(ui.get_input_meter(), 17.0 / 24.0);
                                assert_eq!(ui.get_output_meter(), 6.0 / 7.0);
                            }
                            let energy = if muted { 0.0 } else { 6.0 / 7.0 };
                            assert!((ui.get_visual_energy() - energy).abs() < f32::EPSILON);
                            slint::platform::update_timers_and_animations();
                            assert!(window.draw_if_needed(|renderer| {
                                renderer.render(&mut pixels, size.width as usize);
                            }));
                            let signature =
                                pixels.iter().fold(0u64, |hash, &Rgb8Pixel { r, g, b }| {
                                    hash.wrapping_mul(31).wrapping_add(
                                        u64::from(r) ^ (u64::from(g) << 8) ^ (u64::from(b) << 16),
                                    )
                                });
                            assert_ne!(signature, 0);
                            assert!(
                                signatures.insert(signature),
                                "tema {theme_id}, variante {variant}, acento {accent}, mute {muted}"
                            );
                            if let Some(dir) = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR") {
                                use std::io::Write as _;
                                let theme = [
                                    &["aura-pizarra", "aura-calido"][..],
                                    &["cyber-night-city", "cyber-edgerunners"][..],
                                    &["aero-volt", "aero-matrix", "aero-rojo"][..],
                                ][theme_id][variant];
                                let mode = if muted { "mute" } else { "activo" };
                                let path = PathBuf::from(dir).join(format!(
                                    "{theme}-{accent}-{mode}-{}x{}.ppm",
                                    size.width, size.height
                                ));
                                let mut output =
                                    std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                                writeln!(output, "P6\n{} {}\n255", size.width, size.height)
                                    .unwrap();
                                for &Rgb8Pixel { r, g, b } in &pixels {
                                    output.write_all(&[r, g, b]).unwrap();
                                }
                            }
                        }
                    }
                }
            }
        }
        let size = ui.window().size();
        let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
        for kind in [0, 1] {
            ui.set_manage_kind(kind);
            ui.set_show_presets(true);
            ui.set_manage_pending(5);
            ui.set_manage_message("¿Eliminar «Mi preset»?".into());
            slint::platform::update_timers_and_animations();
            assert!(window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, size.width as usize);
            }));
        }
        ui.hide().unwrap();
    }

    fn test_state(ui: &Studio) -> Rc<RefCell<State>> {
        let mut settings = config::Config::default();
        theme::normalize(&mut settings);
        let params = Arc::new(dsp::Parameters::new(&settings.dsp));
        let state = State {
            config: settings,
            presets: crate::presets::Store::default(),
            presets_writable: false,
            path: std::env::temp_dir().join("micforge-test-config.toml"),
            assets: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            params,
            devices: audio::Devices::default(),
            #[cfg(windows)]
            device_scan: None,
            #[cfg(windows)]
            scan_generation: 0,
            #[cfg(windows)]
            cable_report: String::new(),
            dirty: None,
            writable: false,
            music_dirty: false,
            boot: None,
            feedback: None,
            minimized: false,
            clip_until: None,
            glitch_until: None,
            preview_until: None,
            pending: PendingTheme::default(),
            #[cfg(windows)]
            engine: None,
            #[cfg(windows)]
            probe_levels: None,
            #[cfg(windows)]
            reconnect_at: None,
            #[cfg(windows)]
            retry_step: 0,
            #[cfg(windows)]
            desktop: None,
            #[cfg(windows)]
            hidden_to_tray: false,
            #[cfg(windows)]
            scope: Scope::new(),
        };
        ui.set_band_values(model(state.config.dsp.eq_gain.to_vec()));
        ui.set_dynamics(model(vec![
            state.config.dsp.threshold,
            state.config.dsp.ratio,
            state.config.dsp.attack,
            state.config.dsp.release,
        ]));
        ui.set_mic_extra(slint::ModelRc::from([
            state.config.dsp.high_pass_hz,
            state.config.dsp.gate_close,
            state.config.dsp.makeup,
            state.config.dsp.ceiling,
        ]));
        ui.set_eq_presets(strings(["Personalizado", "Voz seca"]));
        ui.set_mic_presets(strings(["Personalizado", "Podcast"]));
        eq_display(ui, &state.config.dsp);
        Rc::new(RefCell::new(state))
    }

    #[test]
    fn factory_mic_presets_keep_the_current_eq_and_selection() {
        use crate::presets::Kind;

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.invoke_select_preset(0, 2);
        ui.invoke_band_changed(0, 2.5);
        let (gains, selection, count) = {
            let state = state.borrow();
            (
                state.config.dsp.eq_gain,
                state.config.eq_preset.clone(),
                state.presets.entries(Kind::Mic).len(),
            )
        };
        assert!(selection.name.is_some() && selection.modified);
        ui.set_manage_eq(true);
        ui.invoke_select_preset(1, 0);
        assert!(!ui.get_manage_eq());
        for index in 1..=count {
            ui.invoke_select_preset(1, index as i32);
            let state = state.borrow();
            assert_eq!(state.config.dsp.eq_gain, gains);
            assert_eq!(state.config.eq_preset.name, selection.name);
            assert_eq!(state.config.eq_preset.modified, selection.modified);
            assert_eq!(ui.get_mic_preset_index(), index as i32);
            assert!(!ui.get_manage_eq());
        }
    }

    #[test]
    fn user_mic_preset_with_included_eq_applies_it() {
        use crate::presets::{Kind, Preset};

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.invoke_select_preset(0, 2);
        let (gains, selection, index) = {
            let mut state = state.borrow_mut();
            let dsp = state.config.dsp.clone();
            let name = state.config.eq_preset.name.clone();
            ui.set_manage_eq(true);
            let preset = Preset::capture(Kind::Mic, "Mi voz".into(), &dsp, ui.get_manage_eq());
            state.presets.put(preset, false).unwrap();
            let index = state
                .presets
                .entries(Kind::Mic)
                .iter()
                .position(|entry| entry.name() == "Mi voz")
                .unwrap();
            (dsp.eq_gain, name, index as i32 + 1)
        };
        ui.invoke_select_preset(0, 1);
        assert_ne!(state.borrow().config.dsp.eq_gain, gains);
        ui.invoke_select_preset(1, index);
        {
            let state = state.borrow();
            assert_eq!(state.config.dsp.eq_gain, gains);
            assert_eq!(state.config.eq_preset.name, selection);
            assert!(!state.config.eq_preset.modified);
        }
        assert!(ui.get_manage_eq());
        assert_eq!(
            ui.get_status().as_str(),
            "Preset aplicado: Mi voz (incluye EQ)"
        );
        ui.invoke_band_changed(0, 2.5);
        assert!(state.borrow().config.mic_preset.modified);
    }

    #[test]
    fn eq_presets_leave_all_microphone_settings_unchanged() {
        use crate::presets::Kind;

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.invoke_select_preset(1, 2);
        let (settings, count) = {
            let state = state.borrow();
            (state.config.clone(), state.presets.entries(Kind::Eq).len())
        };
        for index in 1..=count {
            ui.invoke_select_preset(0, index as i32);
            let state = state.borrow();
            let mut current = state.config.dsp.clone();
            current.eq_gain = settings.dsp.eq_gain;
            assert_eq!(
                toml::to_string(&current).unwrap(),
                toml::to_string(&settings.dsp).unwrap()
            );
            assert_eq!(state.config.mic_preset.name, settings.mic_preset.name);
            assert_eq!(
                state.config.mic_preset.modified,
                settings.mic_preset.modified
            );
            assert_eq!(ui.get_eq_preset_index(), index as i32);
        }
    }

    #[test]
    fn every_callback_survives_reentrant_slint_setters() {
        use slint::Model as _;
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 690));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        for theme in [0, 1, 2] {
            let before = ui.get_theme_index();
            ui.invoke_theme_changed(theme);
            assert_eq!(
                ui.get_theme_index(),
                before,
                "el tema debe aplicarse después del callback"
            );
            apply_pending(&ui, &state);
            assert_eq!(ui.get_theme_index(), theme);
            for variant in 0..ui.get_variants().row_count() {
                ui.invoke_variant_changed(variant as i32);
                apply_pending(&ui, &state);
                assert_eq!(ui.get_variant_index(), variant as i32);
            }
            for accent in 0..3 {
                ui.invoke_accent_changed(accent);
                apply_pending(&ui, &state);
                assert_eq!(ui.get_accent_index(), accent);
            }
        }

        ui.invoke_gain_changed(7.5);
        assert!((ui.get_gain() - 7.5).abs() < f32::EPSILON);
        ui.invoke_gate_changed(-42.0);
        assert!((ui.get_gate_threshold() + 42.0).abs() < f32::EPSILON);
        for band in 0..5 {
            ui.invoke_band_changed(band, band as f32 - 2.0);
        }
        for dynamics in 0..4 {
            ui.invoke_dynamics_changed(dynamics, [-20.0, 4.0, 12.0, 90.0][dynamics as usize]);
        }
        ui.invoke_denoise_changed(64.0);
        ui.invoke_select_preset(0, 1);
        ui.invoke_manage_preset(0);
        assert!(ui.get_show_presets());
        ui.invoke_preset_action(6, false);
        ui.set_show_presets(false);
        ui.invoke_toggle_mute();
        assert!(ui.get_muted());
        ui.invoke_toggle_monitor();
        ui.invoke_test_cyber();
        ui.set_config_open(true);
        assert!(ui.get_config_open());
        ui.invoke_change_auto_start(true);
        assert!(ui.get_auto_start_audio());
        ui.invoke_change_start_with_windows(true);
        assert!(ui.get_start_with_windows());
        ui.invoke_change_close_to_tray(true);
        assert!(ui.get_close_to_tray());
        #[cfg(windows)]
        {
            ui.invoke_change_tray(true);
            assert!(ui.get_minimize_to_tray());
            ui.invoke_change_hotkey(true);
        }
        ui.invoke_theme_changed(0);
        apply_pending(&ui, &state);
        slint::platform::update_timers_and_animations();
        let size = window.size();
        let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
        assert!(window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, size.width as usize);
        }));
        ui.hide().unwrap();
    }

    /// Regresión del crash al pulsar «Comprobar»: el manejador retenía
    /// `borrow_mut()` y `start_check` volvía a pedir el mismo `RefCell`.
    /// Invoca la acción 10 y cada callback declarado en `app.slint`
    /// (la lista se genera del propio fichero: un callback nuevo sin brazo
    /// aquí hace fallar el test).
    #[test]
    fn comprobar_y_cada_callback_sobreviven_a_la_reentrada() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        {
            let mut app = state.borrow_mut();
            app.config.music.follow_default = false;
            app.config.music.device_command.clear();
            app.config.music.device.clear();
        }
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.show().unwrap();
        ui.set_config_open(true);
        ui.set_music_open(true);
        let pump = slint::platform::update_timers_and_animations;
        // «Comprobar» sin Device válido: antes paniqueaba aquí con
        // «RefCell already mutably borrowed» (music_ui.rs:459).
        ui.invoke_music_action(10, 0, 0., "".into());
        pump();
        assert!(!ui.get_music_view().checking);
        // «Solución de problemas» alterna en cualquier estado.
        ui.invoke_music_action(14, 0, 0., "".into());
        pump();
        let abierto = ui.get_music_view().troubleshooting;
        ui.invoke_music_action(16, 0, 0., "".into());
        pump();
        assert_eq!(ui.get_music_view().troubleshooting, !abierto);
        ui.invoke_music_action(16, 0, 0., "".into());
        pump();
        assert_eq!(ui.get_music_view().troubleshooting, abierto);
        for (action, index, value, text) in [
            (3, 0, 1., ""),
            (1, 1, 0., ""),
            (4, 0, 3., ""),
            (5, 0, 0., ""),
            (5, 0, 1., ""),
            (6, 0, 0., ""),
            (7, 0, -3., ""),
            (15, 1, 2., ""),
            (8, 0, 0., ""),
            (17, 0, 0., ""),
            (0, 0, 0., ""),
            (2, 0, 0., "Device: falso"),
            (12, 0, 1., ""),
            (9, 0, 0., ""),  // «Configurar» solo arma la confirmación.
            (18, 0, 0., ""), // Sin instalación en tests; la escritura se prueba con fixtures.
            (22, 0, 0., ""), // Cancelar sin comprobación en curso.
            (11, 0, 0., ""), // Restaurar sin pendiente: solo refresca.
        ] {
            ui.invoke_music_action(action, index, value, text.into());
            pump();
        }
        // 13, 19, 20 y 21 abren navegador, portapapeles o Explorer: fuera del test.
        let slint_src =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui/app.slint"))
                .unwrap();
        let mut names = Vec::new();
        let mut en_studio = false;
        for line in slint_src.lines() {
            if line.starts_with("export component Studio") {
                en_studio = true;
            }
            if en_studio {
                if let Some(rest) = line.trim().strip_prefix("callback ") {
                    names.push(rest.split('(').next().unwrap().trim().to_owned());
                }
            }
        }
        assert!(names.len() >= 30, "callbacks parseados: {}", names.len());
        let mut skipped = Vec::new();
        let mut quit = false;
        for name in &names {
            match name.as_str() {
                "music-action" => {} // ejercido arriba acción a acción
                "dropdown-picked" => ui.invoke_dropdown_picked(99, 0),
                "nav-back" => ui.invoke_nav_back(),
                "theme-changed" => {
                    ui.invoke_theme_changed(0);
                    apply_pending(&ui, &state);
                }
                "variant-changed" => {
                    ui.invoke_variant_changed(0);
                    apply_pending(&ui, &state);
                }
                "accent-changed" => {
                    ui.invoke_accent_changed(0);
                    apply_pending(&ui, &state);
                }
                "gain-changed" => ui.invoke_gain_changed(5.),
                "denoise-changed" => ui.invoke_denoise_changed(50.),
                "gate-changed" => ui.invoke_gate_changed(-40.),
                "band-changed" => ui.invoke_band_changed(1, 1.),
                "eq-flat" => ui.invoke_eq_flat(),
                "stage-changed" => ui.invoke_stage_changed(1, true),
                "device-changed" => ui.invoke_device_changed(0, 0),
                "toggle-monitor" => ui.invoke_toggle_monitor(),
                "toggle-mute" => ui.invoke_toggle_mute(),
                "set-muted" => ui.invoke_set_muted(true, "test".into()),
                "toggle-engine" | "probe-output" | "repair" => skipped.push(name.clone()),
                "change-auto-start" => ui.invoke_change_auto_start(true),
                "change-start-with-windows" => ui.invoke_change_start_with_windows(true),
                "change-close-to-tray" => ui.invoke_change_close_to_tray(true),
                "change-tray" => ui.invoke_change_tray(true),
                "change-hotkey" => ui.invoke_change_hotkey(false),
                "restore-tray" => ui.invoke_restore_tray(),
                "taskbar-created" => ui.invoke_taskbar_created(),
                "refresh-devices" => skipped.push(name.clone()),
                "devices-enumerated" => ui.invoke_devices_enumerated(),
                "change-output-filter" => ui.invoke_change_output_filter(true),
                "open-sound" => skipped.push(name.clone()),
                "copy-cable-report" => skipped.push(name.clone()),
                "open-guide" => skipped.push(name.clone()),
                "close-install" => ui.invoke_close_install(),
                "reboot-now" => skipped.push(name.clone()),
                "start-auto-setup" => ui.invoke_start_auto_setup(),
                "setup-verified" => ui.invoke_setup_verified(),
                "open-setup-page" => skipped.push(name.clone()),
                "close-setup-wizard" => ui.invoke_close_setup_wizard(),
                "open-setup-wizard" => ui.invoke_open_setup_wizard(),
                "uninstall-cable" => skipped.push(name.clone()),
                "measure" => ui.invoke_measure(),
                "dynamics-changed" => ui.invoke_dynamics_changed(0, -20.),
                "extra-changed" => ui.invoke_extra_changed(0, 100.),
                "select-preset" => ui.invoke_select_preset(0, 0),
                "manage-preset" => ui.invoke_manage_preset(0),
                "preset-action" => ui.invoke_preset_action(6, false),
                "test-cyber" => ui.invoke_test_cyber(),
                "change-config-open" => ui.invoke_change_config_open(true),
                "request-quit" => quit = true, // diferido: cerraría el bucle
                other => panic!("callback sin brazo en el test de regresión: {other}"),
            }
            pump();
        }
        assert_eq!(
            skipped,
            [
                "toggle-engine",
                "probe-output",
                "repair",
                "refresh-devices",
                "open-sound",
                "copy-cable-report",
                "open-guide",
                "reboot-now",
                "open-setup-page",
                "uninstall-cable",
            ]
        );
        assert!(quit);
        ui.invoke_request_quit();
    }

    /// Callbacks que abren cosas externas (navegador, Explorer, Device
    /// Selector, panel de sonido, portapapeles). Ignorado por defecto
    /// porque abre aplicaciones en el escritorio; ejecutar a mano con
    /// `cargo test -- --ignored callbacks_externos`.
    #[test]
    #[ignore = "abre aplicaciones externas; ejecutar manualmente"]
    fn callbacks_externos_no_panican() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.show().unwrap();
        ui.set_config_open(true);
        ui.set_music_open(true);
        let pump = slint::platform::update_timers_and_animations;
        // Reentrada: con el estado prestado, el callback de sonido queda
        // diferido y se aplica al soltar (no debe panicar).
        {
            let _guard = state.borrow_mut();
            ui.invoke_open_sound();
        }
        pump();
        for action in [13, 21, 20, 19] {
            ui.invoke_music_action(action, 0, 0., "".into());
            pump();
        }
        ui.invoke_copy_cable_report();
        pump();
        ui.invoke_open_guide();
        pump();
        ui.invoke_uninstall_cable();
        pump();
        ui.hide().unwrap();
    }

    #[test]
    fn renders_compact_hud_at_target_sizes() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        ui.set_output_valid(true);
        ui.set_running(true);
        ui.set_config_open(false);
        ui.set_inputs(strings(["Micrófono USB"]));
        ui.set_cables(strings(["CABLE Input (VB-Audio)"]));
        ui.set_headphones(strings(["Sin monitor", "Audífonos"]));
        ui.set_latency("Est. ≈38 ms".into());
        ui.set_denoise_percent(42.0);
        let mut settings = config::Config::default();
        settings.dsp.eq_gain = [3.5, -2.0, 1.0, 4.5, 2.0];
        settings.dsp.gain = 12.0;
        settings.dsp.gate_open = -42.0;
        ui.set_band_values(model(settings.dsp.eq_gain.to_vec()));
        ui.set_mic_extra(slint::ModelRc::from([80.0, -45.0, 2.0, -1.0]));
        ui.set_eq_presets(strings(["Personalizado", "Voz seca"]));
        ui.set_mic_presets(strings(["Personalizado", "Podcast"]));
        show_dynamics(&ui, &settings.dsp);
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        let output = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR").map(PathBuf::from);
        let cases = [
            ("aura-pizarra", 0usize, 0usize, 0usize),
            ("aura-calido", 0, 1, 0),
            ("night-city", 1, 0, 0),
            ("edgerunners", 1, 1, 0),
            ("gamer-rgb", 2, 0, 0),
            ("matrix", 2, 1, 0),
            ("sangre", 2, 2, 0),
        ];
        for size in [PhysicalSize::new(960, 620), PhysicalSize::new(1093, 614)] {
            window.set_size(size);
            let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
            for (label, theme_id, variant, accent) in cases {
                settings.theme = theme_id;
                settings.variant = variant;
                settings.accent = accent;
                theme::apply(&ui, &settings, assets, true);
                eq_display(&ui, &settings.dsp);
                slint::platform::update_timers_and_animations();
                assert!(window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, size.width as usize);
                }));
                let signature = pixels.iter().fold(0u64, |hash, &Rgb8Pixel { r, g, b }| {
                    hash.wrapping_mul(31)
                        .wrapping_add(u64::from(r) ^ (u64::from(g) << 8) ^ (u64::from(b) << 16))
                });
                assert_ne!(signature, 0);
                if let Some(dir) = &output {
                    use std::io::Write as _;
                    let path = dir.join(format!("{label}-{}x{}.ppm", size.width, size.height));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }

                    // Misma pantalla con el desplegable abierto sobre medidor y perillas.
                    let dropdown = ui.global::<Dropdown>();
                    dropdown.set_model(slint::ModelRc::from([
                        slint::SharedString::from("Personalizado"),
                        slint::SharedString::from("Mic bajo (boost)"),
                        slint::SharedString::from("Voz clara"),
                        slint::SharedString::from("Streaming cálido"),
                        slint::SharedString::from("Sala ruidosa"),
                        slint::SharedString::from("Laptop integrado"),
                    ]));
                    dropdown.set_owner(1);
                    dropdown.set_current_index(1);
                    dropdown.set_highlighted(1);
                    dropdown.set_anchor_x(size.width as f32 - 220.0);
                    dropdown.set_anchor_y(210.0);
                    dropdown.set_anchor_w(150.0);
                    dropdown.set_anchor_h(33.0);
                    dropdown.set_open(true);
                    slint::platform::update_timers_and_animations();
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!(
                        "{label}-dropdown-{}x{}.ppm",
                        size.width, size.height
                    ));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                    dropdown.set_open(false);

                    ui.invoke_change_config_open(true);
                    slint::platform::update_timers_and_animations();
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!(
                        "{label}-advanced-{}x{}.ppm",
                        size.width, size.height
                    ));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                    ui.invoke_change_config_open(false);
                }
            }
        }
        ui.hide().unwrap();
    }

    #[test]
    fn fifty_theme_changes_are_coalesced_and_do_not_destroy_the_selector() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 690));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        for step in 0..50 {
            ui.invoke_theme_changed(step % 3);
            assert_eq!(
                ui.get_theme_index(),
                0,
                "el tema no debe aplicarse dentro del callback"
            );
        }
        apply_pending(&ui, &state);
        assert_eq!(ui.get_theme_index(), 49 % 3);
        slint::platform::update_timers_and_animations();
        let size = window.size();
        let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
        assert!(window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, size.width as usize);
        }));
        ui.hide().unwrap();
    }

    #[test]
    fn frequency_labels_are_identical_in_every_theme() {
        use slint::Model as _;
        let expected = ["100 Hz", "330 Hz", "1 kHz", "3,3 kHz", "8,5 kHz"];
        assert_eq!(config::Dsp::default().eq_hz.map(frequency_label), expected);

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let mut settings = config::Config::default();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        for theme_id in 0..3 {
            settings.theme = theme_id;
            theme::apply(&ui, &settings, assets, true);
            eq_display(&ui, &settings.dsp);
            let labels = ui.get_band_labels();
            assert_eq!(labels.row_count(), expected.len());
            for (index, want) in expected.iter().enumerate() {
                let got = labels.row_data(index).unwrap();
                assert_eq!(got.as_str(), *want, "tema {theme_id}, banda {index}");
            }
        }
        ui.hide().unwrap();
    }

    fn flush_dropdown() {
        for _ in 0..8 {
            i_slint_core::tests::slint_mock_elapsed_time(50);
            slint::platform::update_timers_and_animations();
        }
    }

    #[test]
    fn dropdown_picks_change_state_for_all_nine_owners() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        {
            let mut guard = state.borrow_mut();
            guard.devices.inputs = vec!["Mic A".into(), "Mic B".into()];
            guard.devices.cables = vec![
                "CABLE Input (VB-Audio Virtual Cable)".into(),
                "CABLE-B Input (VB-Audio Virtual Cable)".into(),
            ];
            guard.devices.captures = vec![
                "CABLE Output (VB-Audio Virtual Cable)".into(),
                "CABLE-B Output (VB-Audio Virtual Cable)".into(),
            ];
            guard.devices.monitors = vec!["Sin monitor".into(), "Aud A".into(), "Aud B".into()];
        }
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.set_eq_presets(strings(["Personalizado", "Plano", "Voz clara"]));
        ui.set_mic_presets(strings(["Personalizado", "Mic bajo (boost)", "Streaming"]));

        for owner in 0..=8 {
            let d = ui.global::<Dropdown>();
            d.set_owner(owner);
            d.set_model(slint::ModelRc::from([
                slint::SharedString::from("cero"),
                slint::SharedString::from("uno"),
                slint::SharedString::from("dos"),
            ]));
            d.set_current_index(0);
            d.set_highlighted(0);
            d.set_open(true);
            d.invoke_choose(1);
            flush_dropdown();
            assert!(
                !ui.global::<Dropdown>().get_open(),
                "owner {owner} no cerró"
            );
        }
        assert_eq!(ui.get_theme_index(), 1, "theme");
        assert_eq!(ui.get_variant_index(), 1, "variant");
        assert_eq!(ui.get_accent_index(), 1, "accent");
        assert_eq!(ui.get_input_index(), 1, "mic");
        assert_eq!(ui.get_cable_index(), 1, "cable");
        assert_eq!(ui.get_headphone_index(), 1, "headphones");
        assert_eq!(ui.get_eq_preset_index(), 1, "eq preset");
        assert_eq!(ui.get_mic_preset_index(), 1, "mic preset");
        assert_eq!(ui.get_eq_preset_index(), 1, "manage preset");
        assert!(!state.borrow().config.eq_preset.name.is_none() || ui.get_manage_kind() == 1);
        ui.hide().unwrap();
    }

    #[test]
    fn dropdown_keyboard_close_and_scroll_beyond_six_rows() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        state.borrow_mut().devices.inputs = (0..10).map(|i| format!("Mic {i}")).collect();
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        let d = ui.global::<Dropdown>();
        d.set_owner(0);
        d.set_model(slint::ModelRc::from([
            slint::SharedString::from("AURA"),
            slint::SharedString::from("Cyberpunk"),
            slint::SharedString::from("GAMER"),
        ]));
        d.set_highlighted(0);
        d.set_current_index(0);
        d.set_open(true);
        d.invoke_close();
        flush_dropdown();
        assert_eq!(ui.get_theme_index(), 0, "Esc no debe elegir");

        d.set_owner(3);
        let names: Vec<_> = (0..10)
            .map(|i| slint::SharedString::from(format!("Mic {i}")))
            .collect();
        d.set_model(slint::ModelRc::from(names.as_slice()));
        d.set_highlighted(0);
        d.set_offset(0.0);
        d.set_open(true);
        d.invoke_move_by(1);
        d.invoke_move_by(1);
        assert_eq!(d.get_highlighted(), 2, "↓↓");
        let picked = d.get_highlighted();
        d.invoke_choose(picked);
        flush_dropdown();
        assert_eq!(ui.get_input_index(), 2, "Enter elige la fila 3");

        d.set_highlighted(0);
        d.set_open(true);
        for _ in 0..8 {
            d.invoke_move_by(1);
        }
        assert_eq!(d.get_highlighted(), 8);
        assert!(d.get_offset() > 0.0, "scroll debe desplazar la lista");
        d.invoke_choose(d.get_highlighted());
        flush_dropdown();
        assert_eq!(ui.get_input_index(), 8, "ítem fuera de vista");
        ui.hide().unwrap();
    }

    #[test]
    fn seven_theme_states_are_reachable_only_from_dropdown() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let d = ui.global::<Dropdown>();
        let options = |n: usize| {
            slint::ModelRc::from(
                (0..n)
                    .map(|i| slint::SharedString::from(format!("opción {i}")))
                    .collect::<Vec<_>>()
                    .as_slice(),
            )
        };
        let states = [
            (0usize, 0usize, 0usize),
            (0, 1, 1),
            (0, 1, 2),
            (1, 0, 0),
            (1, 1, 1),
            (2, 0, 0),
            (2, 2, 0),
        ];
        for (theme, variant, accent) in states {
            d.set_owner(0);
            d.set_model(options(3));
            d.set_open(true);
            d.invoke_choose(theme as i32);
            flush_dropdown();
            d.set_owner(1);
            d.set_model(options(3));
            d.set_open(true);
            d.invoke_choose(variant as i32);
            flush_dropdown();
            if theme != 2 {
                d.set_owner(2);
                d.set_model(options(3));
                d.set_open(true);
                d.invoke_choose(accent as i32);
                flush_dropdown();
            }
            assert_eq!(ui.get_theme_index(), theme as i32, "tema");
            assert_eq!(ui.get_variant_index(), variant as i32, "variante");
            if theme != 2 {
                assert_eq!(ui.get_accent_index(), accent as i32, "acento");
            }
        }
        ui.hide().unwrap();
    }

    #[test]
    fn mouse_click_opens_and_selects_from_dropdown() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let adapter: i_slint_core::window::WindowAdapterRc = window.clone();

        // Click en el selector de tema de la cabecera.
        i_slint_core::tests::slint_send_mouse_click(625.0, 38.0, &adapter);
        flush_dropdown();
        assert!(
            ui.global::<Dropdown>().get_open(),
            "el clic no abrió el desplegable"
        );

        // Click en la segunda fila (Cyberpunk).
        i_slint_core::tests::slint_send_mouse_click(655.0, 120.0, &adapter);
        flush_dropdown();
        assert_eq!(ui.get_theme_index(), 1, "el clic en la fila no eligió");
        ui.hide().unwrap();
    }

    #[test]
    fn navigation_back_and_escape_close_advanced() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        ui.invoke_change_config_open(true);
        flush_dropdown();
        assert_eq!(ui.global::<Navigation>().get_view(), 1);
        ui.invoke_nav_back();
        flush_dropdown();
        assert!(!ui.get_config_open(), "Volver no cerró Avanzado");

        ui.invoke_change_config_open(true);
        flush_dropdown();
        ui.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: slint::platform::Key::Escape.into(),
            });
        flush_dropdown();
        assert!(!ui.get_config_open(), "Esc no cerró Avanzado");
        ui.hide().unwrap();
    }

    #[test]
    fn wcag_primary_and_highlight_contrast_in_every_variant() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        for (theme_id, variants) in [
            &["Pizarra", "Cálido"][..],
            &["Night City", "Edgerunners"][..],
            &["RGB", "Matrix", "Sangre"][..],
        ]
        .into_iter()
        .enumerate()
        {
            for (variant, name) in variants.iter().enumerate() {
                let mut worst = [f64::INFINITY; 2];
                for accent in 0..if theme_id == 2 { 1 } else { 3 } {
                    let config = config::Config {
                        theme: theme_id,
                        variant,
                        accent,
                        ..Default::default()
                    };
                    theme::apply(&ui, &config, Path::new(env!("CARGO_MANIFEST_DIR")), false);
                    let palette = ui.global::<Theme>();
                    for (index, (fg, bg)) in [
                        (palette.get_primary_text(), palette.get_primary_bg()),
                        (palette.get_highlight_text(), palette.get_highlight_bg()),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let fg = theme::luminance(fg);
                        let bg = theme::luminance(bg);
                        let contrast = (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05);
                        assert!(contrast >= 4.5, "{name}/{accent}/{index}: {contrast:.3}");
                        worst[index] = worst[index].min(contrast);
                    }
                }
                println!(
                    "{name}: primario {:.3}:1, resaltado {:.3}:1",
                    worst[0], worst[1]
                );
            }
        }
    }

    #[test]
    fn presets_closes_with_escape_and_alt_left_from_keyboard_events() {
        use slint::platform::{Key, WindowEvent};

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        attach(&ui, test_state(&ui), Rc::new(Timer::default()));

        let press = |key: Key| {
            ui.window()
                .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        };
        let release = |key: Key| {
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        };
        let open = || {
            ui.invoke_manage_preset(0);
            flush_dropdown();
            assert!(ui.get_show_presets());
            assert_eq!(ui.global::<Navigation>().get_view(), 2);
        };

        open();
        press(Key::Escape);
        release(Key::Escape);
        flush_dropdown();
        assert!(!ui.get_show_presets());
        assert_eq!(ui.global::<Navigation>().get_view(), 0);

        open();
        press(Key::LeftArrow);
        release(Key::LeftArrow);
        flush_dropdown();
        assert!(
            ui.get_show_presets(),
            "Izquierda sola no debe cerrar Presets"
        );

        press(Key::Alt);
        press(Key::LeftArrow);
        release(Key::LeftArrow);
        release(Key::Alt);
        flush_dropdown();
        assert!(!ui.get_show_presets());
        assert_eq!(ui.global::<Navigation>().get_view(), 0);
        ui.hide().unwrap();
    }

    #[test]
    fn mouse_click_opens_each_visible_owner() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let adapter: i_slint_core::window::WindowAdapterRc = window.clone();
        ui.set_variants(strings(["Pizarra", "Cálido"]));
        ui.set_eq_presets(strings(["Personalizado", "Plano", "Voz clara"]));
        ui.set_mic_presets(strings(["Personalizado", "Mic bajo (boost)", "Streaming"]));

        // (x, y, owner esperado): tema, variante, acento, preset EQ, preset mic.
        for (x, y, owner) in [
            (625.0, 38.0, 0),
            (760.0, 38.0, 1),
            (885.0, 38.0, 2),
            (270.0, 155.0, 6),
            (745.0, 155.0, 7),
        ] {
            i_slint_core::tests::slint_send_mouse_click(x, y, &adapter);
            flush_dropdown();
            let d = ui.global::<Dropdown>();
            assert!(d.get_open(), "owner {owner}: el clic en ({x},{y}) no abrió");
            assert_eq!(d.get_owner(), owner, "owner incorrecto");
            d.invoke_close();
            flush_dropdown();
        }
        ui.hide().unwrap();
    }

    #[test]
    fn theme_change_survives_busy_state() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        let guard = state.borrow_mut();
        ui.invoke_theme_changed(1);
        drop(guard);
        for _ in 0..12 {
            flush_dropdown();
        }
        assert_eq!(
            ui.get_theme_index(),
            1,
            "cambio perdido con RefCell ocupado"
        );
        ui.hide().unwrap();
    }

    #[test]
    fn captures_button_states_headless() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let settings = config::Config {
            theme: 1,
            variant: 0,
            accent: 0,
            ..Default::default()
        };
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        theme::apply(&ui, &settings, assets, true);
        let output = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR").map(PathBuf::from);
        if let Some(dir) = output {
            use std::io::Write as _;
            for size in [PhysicalSize::new(960, 620), PhysicalSize::new(1093, 614)] {
                window.set_size(size);
                for state in -1..=3 {
                    ui.global::<crate::TestState>().set_button_state(state);
                    slint::platform::update_timers_and_animations();
                    let mut pixels =
                        vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, size.width as usize);
                    }));
                    let path = dir.join(format!(
                        "cyber-yellow-state-{}-{}x{}.ppm",
                        state, size.width, size.height
                    ));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                }
            }
            ui.global::<crate::TestState>().set_button_state(-1);
        }
        ui.hide().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn cable_probe_distinguishes_silence_from_a_bad_route() {
        assert_eq!(cable_probe_status(0.02, -120.0, -120.0).0, 0);
        assert_eq!(cable_probe_status(0.0, -120.0, -120.0).0, 1);
        assert_eq!(cable_probe_status(0.0, -20.0, -120.0).0, 1);
        assert_eq!(cable_probe_status(0.0, -20.0, -25.0).0, 2);
    }

    #[test]
    fn registered_music_output_has_status_without_a_check_button() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        state.borrow_mut().config.music.active = true;
        music_ui::preview(&ui, &state.borrow(), 7);
        let view = ui.get_music_view();
        assert_eq!(view.action_kind, 0);
        assert!(view.status.contains("Procesamiento de audio sin medir"));
    }

    #[cfg(windows)]
    #[test]
    fn reconnect_backoff_and_disable_use_a_simulated_clock() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        let mut state = state.borrow_mut();
        let mut now = Instant::now();
        state.schedule_retry(&ui, now);
        assert!(state.reconnect_at.is_none());
        state.config.audio.auto_reconnect = true;
        state.schedule_retry(&ui, now);
        for delay in [2, 5, 10, 30, 30] {
            let due = now + Duration::from_secs(delay);
            assert_eq!(state.reconnect_at, Some(due));
            state.retry_if_due(&ui, due - Duration::from_millis(1), |_| {
                panic!("antes del plazo")
            });
            state.retry_if_due(&ui, due, |_| false);
            now = due;
        }
        state.config.audio.auto_reconnect = false;
        state.retry_if_due(&ui, now + Duration::from_secs(30), |_| {
            panic!("reconexión apagada")
        });
        assert_eq!(state.reconnect_at, None);
        assert_eq!(state.retry_step, 0);
        assert!(!ui.get_retrying());
    }

    #[cfg(windows)]
    #[test]
    fn initial_scan_preserves_output_chosen_while_it_was_running() {
        use crate::cable::{CableState, Report};

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        let mut state = state.borrow_mut();
        state.config.setup.dismissed = true;
        state.scan_generation = 1;
        state.config.audio.cable = "Salida física seleccionada".into();
        let scan = || {
            (
                Ok(audio::Devices {
                    cables: vec!["CABLE Input".into()],
                    monitors: vec!["Salida física seleccionada".into()],
                    ..Default::default()
                }),
                Report {
                    state: CableState::Ready,
                    details: "Prueba de escaneo".into(),
                    missing_capture: false,
                },
            )
        };
        state.apply_scanned_devices(&ui, 0, "", scan());
        assert!(state.devices.cables.is_empty());
        state.apply_scanned_devices(&ui, 1, "", scan());
        assert_eq!(state.devices.cables, ["CABLE Input"]);
        assert_eq!(state.config.audio.cable, "Salida física seleccionada");
    }

    fn legacy_spectrum(wave: &[f32; 480]) -> [f32; 48] {
        use std::f32::consts::TAU;
        let window: [f32; 480] =
            std::array::from_fn(|i| wave[i] * (0.5 - 0.5 * (TAU * i as f32 / 479.0).cos()));
        std::array::from_fn(|bin| {
            let hz = 100.0 * 180.0_f32.powf(bin as f32 / 47.0);
            let coefficient = 2.0 * (TAU * hz / dsp::RATE as f32).cos();
            let (last, previous) = window.iter().fold((0.0, 0.0), |(last, previous), &x| {
                (x + coefficient * last - previous, last)
            });
            let strength = (last * last + previous * previous - coefficient * last * previous)
                .max(0.0)
                .sqrt()
                / 120.0;
            0.985 - meter(dsp::db(strength)) * 0.96
        })
    }

    #[test]
    fn spectrum_matches_legacy_for_silence_impulse_and_tones() {
        let scope = Scope::new();
        let impulse = std::array::from_fn(|i| if i == 240 { 1.0 } else { 0.0 });
        let tone = std::array::from_fn(|i| {
            let t = std::f32::consts::TAU * i as f32 / dsp::RATE as f32;
            (t * 127.0).sin() * 0.7 + (t * 12_500.0).sin() * 0.2
        });
        for wave in [[0.0; 480], impulse, tone] {
            assert_eq!(
                spectrum(&wave, &scope.hann, &scope.goertzel_coeffs),
                legacy_spectrum(&wave)
            );
        }
    }

    #[test]
    #[ignore = "medición comparativa del espectro sin audio ni ventana"]
    fn bench_spectrum() {
        use std::hint::black_box;
        let scope = Scope::new();
        let wave = std::array::from_fn(|i| (i as f32 * 0.11).sin());
        for cached in [false, true, true, false, false, true] {
            let start = Instant::now();
            for _ in 0..2_000 {
                let input = black_box(&wave);
                let result = if cached {
                    spectrum(
                        input,
                        black_box(&scope.hann),
                        black_box(&scope.goertzel_coeffs),
                    )
                } else {
                    legacy_spectrum(input)
                };
                black_box(result);
            }
            println!(
                "cached={cached} frames=2000 duration_us={}",
                start.elapsed().as_micros()
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn setup_overlay_dismisses_reopens_and_preserves_audio_preferences() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(640, 480));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        cable_wizard_callbacks(&ui, &state);
        let path = std::env::temp_dir().join(format!("micforge-setup-{}.toml", std::process::id()));
        {
            let mut state = state.borrow_mut();
            state.path = path.clone();
            state.writable = true;
            state.config.audio.auto_reconnect = true;
        }

        ui.invoke_open_setup_wizard();
        assert!(ui.get_setup_wizard_open());
        assert_eq!(ui.get_setup_stage(), "consent");
        ui.set_setup_stage("progress".into());
        ui.invoke_close_setup_wizard();
        assert!(ui.get_setup_wizard_open());
        ui.set_setup_stage("error".into());
        ui.invoke_close_setup_wizard();
        assert!(!ui.get_setup_wizard_open());
        assert!(state.borrow().config.setup.dismissed);
        assert!(config::load(&path).unwrap().setup.dismissed);

        ui.invoke_open_setup_wizard();
        assert_eq!(ui.get_setup_stage(), "consent");
        ui.set_setup_stage("done".into());
        ui.invoke_setup_verified();
        let state = state.borrow();
        assert!(state.config.setup.completed);
        assert!(!state.config.setup.dismissed);
        assert!(state.config.audio.auto_reconnect);
        assert!(!state.config.auto_start_audio);
        let saved = config::load(&path).unwrap();
        assert!(saved.setup.completed);
        assert!(!saved.setup.dismissed);
        assert!(saved.audio.auto_reconnect);
        assert!(!saved.auto_start_audio);
        std::fs::remove_file(&path).unwrap();
        ui.hide().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn captures_cable_notices_and_allows_a_selected_alternate_output() {
        use crate::cable::{CableState, Report};
        use std::io::Write;

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let size = PhysicalSize::new(960, 900);
        window.set_size(size);
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        ui.set_config_open(true);
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let output = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR").map(PathBuf::from);
        let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
        for (theme, name) in ["aura", "cyberpunk", "gamer"].into_iter().enumerate() {
            theme::apply(
                &ui,
                &config::Config {
                    theme,
                    ..Default::default()
                },
                Path::new(env!("CARGO_MANIFEST_DIR")),
                true,
            );
            state.borrow_mut().config.audio.cable.clear();
            state.borrow().show_outputs(&ui);
            for (case, cable_state) in [
                ("disabled", CableState::DisabledOrHidden),
                ("missing", CableState::Missing),
                ("unknown", CableState::Unknown("prueba".into())),
                ("capture-missing", CableState::Ready),
                ("alternate", CableState::DisabledOrHidden),
            ] {
                let ready = cable_state == CableState::Ready;
                state.borrow_mut().apply_device_scan(
                    &ui,
                    (
                        Ok(audio::Devices {
                            cables: if ready {
                                vec!["CABLE Input".into()]
                            } else {
                                vec![]
                            },
                            inputs: vec!["Micrófono".into()],
                            monitors: vec!["Ruta alternativa".into()],
                            ..Default::default()
                        }),
                        Report {
                            state: cable_state,
                            missing_capture: ready,
                            details: case.into(),
                        },
                    ),
                    false,
                    false,
                );
                assert_eq!(ui.get_output_valid(), ready);
                assert_eq!(ui.get_missing_capture(), ready);
                if case == "alternate" {
                    ui.invoke_change_output_filter(true);
                    ui.invoke_device_changed(1, 0);
                    assert!(ui.get_output_valid() && ui.get_unrecognized_output());
                    ui.invoke_change_output_filter(false);
                    assert!(ui.get_output_valid());
                    assert_eq!(ui.get_cables().row_count(), 1);
                }
                slint::platform::update_timers_and_animations();
                assert!(window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, size.width as usize);
                }));
                flush_dropdown();
                window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, size.width as usize);
                });
                if let Some(dir) = &output {
                    let path = dir.join(format!("cable-{name}-{case}.ppm"));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                }
            }
        }
        ui.hide().unwrap();
    }

    #[test]
    fn theme_change_after_three_failed_retries_is_not_applied() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let log = state.borrow().path.clone();
        let _ = std::fs::remove_file(&log);

        let guard = state.borrow_mut();
        ui.invoke_theme_changed(2);
        for _ in 0..6 {
            flush_dropdown();
        }
        drop(guard);
        flush_dropdown();

        assert_eq!(
            ui.get_theme_index(),
            0,
            "tema no aplicado no debe mostrarse"
        );
        // El log no se escribe si el RefCell sigue ocupado al agotar los reintentos;
        // aquí solo se verifica que la UI no muestra un tema no aplicado.
        let _ = log;
        ui.hide().unwrap();
    }

    #[test]
    fn mute_succeeds_even_when_state_is_borrowed() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let state = test_state(&ui);
        let params = state.borrow().params.clone();
        attach(&ui, state.clone(), Rc::new(Timer::default()));

        let _guard = state.borrow_mut();
        ui.invoke_set_muted(true, "atajo".into());
        assert!(params.mute.load(Relaxed));
        assert!(ui.get_muted());

        ui.invoke_set_muted(false, "bandeja".into());
        assert!(!params.mute.load(Relaxed));
        assert!(!ui.get_muted());

        ui.invoke_toggle_mute();
        assert!(params.mute.load(Relaxed));
        assert!(ui.get_muted());
        ui.hide().unwrap();
    }

    #[test]
    fn save_nonblocking_does_not_panic_when_state_is_borrowed() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        let log_path = state.borrow().path.clone();

        {
            let _guard = state.borrow_mut();
            assert!(!save_nonblocking(&state, &ui, &log_path));
        }
        assert!(save_nonblocking(&state, &ui, &log_path));
    }

    #[test]
    fn shutdown_steps_order_and_timeout_with_blocking_engine() {
        let log_path = std::env::temp_dir().join("micforge-test-shutdown.log");
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let o1 = order.clone();
        let o2 = order.clone();
        let o3 = order.clone();
        let o4 = order.clone();

        run_shutdown_steps(
            &log_path,
            Duration::from_millis(500),
            move || o1.lock().unwrap().push("hide"),
            move || {
                o2.lock().unwrap().push("save");
                true
            },
            move || o3.lock().unwrap().push("stop"),
            move || o4.lock().unwrap().push("cleanup"),
            |_| panic!("no debe vencer el timeout cuando el motor para rápido"),
        );
        assert_eq!(
            *order.lock().unwrap(),
            vec!["hide", "save", "stop", "cleanup"]
        );

        // Simular motor bloqueado: el watchdog debe disparar on_timeout en ~80 ms.
        let (tx, rx) = std::sync::mpsc::channel();
        let started = Instant::now();
        run_shutdown_steps(
            &log_path,
            Duration::from_millis(80),
            || {},
            || true,
            || std::thread::sleep(Duration::from_millis(350)),
            || {},
            move |step| {
                let _ = tx.send((step, started.elapsed()));
            },
        );
        let (step, elapsed) = rx.recv_timeout(Duration::from_millis(300)).unwrap();
        assert_eq!(step, "stop_engine");
        assert!(elapsed >= Duration::from_millis(60));
        let _ = std::fs::remove_file(&log_path);
    }

    #[test]
    fn muted_button_contrast_and_capture_in_seven_variants() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        window.set_size(PhysicalSize::new(960, 620));
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cases = [
            ("aura-pizarra", 0usize, 0usize),
            ("aura-calido", 0, 1),
            ("cyber-night-city", 1, 0),
            ("cyber-edgerunners", 1, 1),
            ("aero-volt", 2, 0),
            ("aero-matrix", 2, 1),
            ("aero-rojo", 2, 2),
        ];
        ui.set_muted(true);
        let output = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR").map(PathBuf::from);
        let size = window.size();
        let mut pixels = vec![Rgb8Pixel::default(); size.width as usize * size.height as usize];
        for (name, theme_id, variant) in cases {
            let config = config::Config {
                theme: theme_id,
                variant,
                accent: 0,
                ..Default::default()
            };
            theme::apply(&ui, &config, assets, true);
            let palette = ui.global::<Theme>();
            let fg = slint::Color::from_rgb_u8(255, 255, 255);
            let danger = palette.get_danger();
            let mix = |a: u8, b: u8| (f64::from(a) * 0.55 + f64::from(b) * 0.45).round() as u8;
            let button_bg = slint::Color::from_rgb_u8(
                mix(0x1c, danger.red()),
                mix(0x07, danger.green()),
                mix(0x0d, danger.blue()),
            );
            let lum_fg = theme::luminance(fg);
            let lum_bg = theme::luminance(button_bg);
            let contrast = (lum_fg.max(lum_bg) + 0.05) / (lum_fg.min(lum_bg) + 0.05);
            assert!(
                contrast >= 4.5,
                "contraste insuficiente en botón silenciado ({name}): {contrast:.2}:1"
            );

            slint::platform::update_timers_and_animations();
            assert!(window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, size.width as usize);
            }));
            if let Some(dir) = &output {
                use std::io::Write as _;
                let path = dir.join(format!(
                    "muted-btn-{name}-{}x{}.ppm",
                    size.width, size.height
                ));
                let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                writeln!(file, "P6\n{} {}\n255", size.width, size.height).unwrap();
                for &Rgb8Pixel { r, g, b } in &pixels {
                    file.write_all(&[r, g, b]).unwrap();
                }
            }
        }
        ui.hide().unwrap();
    }

    /// Capturas A/B de las perillas: 7 combos x 2 tamaños x 5 estados.
    /// MICFORGE_TEST_PREVIEW_DIR/knob contiene los PPM.
    #[test]
    fn captures_knob_states_in_seven_variants() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        let Some(dir) = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR")
            .map(PathBuf::from)
            .map(|dir| dir.join("knob"))
        else {
            ui.hide().unwrap();
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cases = [
            ("aura-pizarra", 0usize, 0usize),
            ("aura-calido", 0, 1),
            ("cyber-night-city", 1, 0),
            ("cyber-edgerunners", 1, 1),
            ("aero-volt", 2, 0),
            ("aero-matrix", 2, 1),
            ("aero-rojo", 2, 2),
        ];
        let states = [
            ("normal", -1),
            ("hover", 0),
            ("pressed", 1),
            ("focus", 2),
            ("disabled", 3),
        ];
        use std::io::Write as _;
        for (name, theme_id, variant) in cases {
            let config = config::Config {
                theme: theme_id,
                variant,
                accent: 0,
                ..Default::default()
            };
            theme::apply(&ui, &config, assets, true);
            for (width, height) in [(960u32, 620u32), (1093, 614)] {
                let size = PhysicalSize::new(width, height);
                window.set_size(size);
                for (state_name, state) in states {
                    ui.global::<crate::TestState>().set_knob_state(state);
                    slint::platform::update_timers_and_animations();
                    let mut pixels = vec![Rgb8Pixel::default(); width as usize * height as usize];
                    assert!(window.draw_if_needed(|renderer| {
                        renderer.render(&mut pixels, width as usize);
                    }));
                    let path = dir.join(format!("knob-{name}-{state_name}-{width}x{height}.ppm"));
                    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    writeln!(file, "P6\n{width} {height}\n255").unwrap();
                    for &Rgb8Pixel { r, g, b } in &pixels {
                        file.write_all(&[r, g, b]).unwrap();
                    }
                }
            }
        }
        ui.global::<crate::TestState>().set_knob_state(-1);
        ui.hide().unwrap();
    }

    #[test]
    fn captures_advanced_music_in_seven_variants() {
        use std::io::Write;
        let Some(dir) = std::env::var_os("MICFORGE_MUSIC_PREVIEW_DIR").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let size = PhysicalSize::new(960, 620);
        window.set_size(size);
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        {
            let mut app = state.borrow_mut();
            app.devices
                .monitors
                .push("Altavoces (Realtek(R) Audio)".into());
            app.config.music.device = app.devices.monitors[0].clone();
            app.config.music.profile = 4;
            app.config.music.gain = crate::music::PROFILES[4].1;
        }
        attach(&ui, state, Rc::new(Timer::default()));
        ui.show().unwrap();
        ui.set_config_open(true);
        ui.set_music_open(true);
        ui.invoke_music_action(14, 0, 0., "".into());
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_music_view().values.row_count(), 10);
        for (name, id, variant) in [
            ("aura-pizarra", 0, 0),
            ("aura-calido", 0, 1),
            ("night-city", 1, 0),
            ("edgerunners", 1, 1),
            ("gamer-rgb", 2, 0),
            ("gamer-matrix", 2, 1),
            ("gamer-sangre", 2, 2),
        ] {
            let cfg = config::Config {
                theme: id,
                variant,
                ..Default::default()
            };
            theme::apply(&ui, &cfg, Path::new(env!("CARGO_MANIFEST_DIR")), false);
            slint::platform::update_timers_and_animations();
            let mut pixels = vec![Rgb8Pixel::default(); 960 * 620];
            assert!(window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, 960);
            }));
            let mut file = std::io::BufWriter::new(
                std::fs::File::create(dir.join(format!("{name}.ppm"))).unwrap(),
            );
            writeln!(file, "P6\n960 620\n255").unwrap();
            for Rgb8Pixel { r, g, b } in pixels {
                file.write_all(&[r, g, b]).unwrap();
            }
        }
        ui.hide().unwrap();
    }

    #[test]
    fn captures_music_states_in_seven_variants() {
        use std::io::Write;
        let Some(dir) = std::env::var_os("MICFORGE_MUSIC_STATES_DIR").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let size = PhysicalSize::new(960, 620);
        window.set_size(size);
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        {
            let mut app = state.borrow_mut();
            app.devices
                .monitors
                .push("razer Auriculares (2- Realtek(R) Audio)".into());
            app.devices
                .monitors
                .push("Altavoces (2- Realtek(R) Audio)".into());
            app.devices
                .monitors
                .push("CABLE Input (VB-Audio Virtual Cable)".into());
            let first = app.devices.monitors[0].clone();
            let music = &mut app.config.music;
            music.device = first;
            music.device_command = "Device: {32aca51c-4f63-4a50-9b73-195882c87407}".into();
            music.profile = 1;
            music.gain = crate::music::PROFILES[1].1;
        }
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        ui.show().unwrap();
        ui.set_config_open(true);
        ui.set_music_open(true);
        let scenarios = [
            "0-instalar",
            "1-sin-permiso",
            "2-sin-include",
            "3-include-fuera",
            "4-sin-device",
            "5-sin-registro",
            "6-sin-aplicar",
            "7-configurado",
            "8-comprobado",
            "9-pregunta",
            "10-restaurar",
            "11-aviso-entrada",
            "12-comprobando",
        ];
        for (scenario, label) in scenarios.into_iter().enumerate() {
            {
                let mut app = state.borrow_mut();
                app.config.music.pending_restore = scenario == 10;
                app.config.music.device_command = if scenario == 4 {
                    String::new()
                } else {
                    "Device: {32aca51c-4f63-4a50-9b73-195882c87407}".into()
                };
            }
            music_ui::preview(&ui, &state.borrow(), scenario);
            slint::platform::update_timers_and_animations();
            for (name, id, variant) in [
                ("aura-pizarra", 0, 0),
                ("aura-calido", 0, 1),
                ("night-city", 1, 0),
                ("edgerunners", 1, 1),
                ("gamer-rgb", 2, 0),
                ("gamer-matrix", 2, 1),
                ("gamer-sangre", 2, 2),
            ] {
                let cfg = config::Config {
                    theme: id,
                    variant,
                    ..Default::default()
                };
                theme::apply(&ui, &cfg, Path::new(env!("CARGO_MANIFEST_DIR")), false);
                slint::platform::update_timers_and_animations();
                let mut pixels = vec![Rgb8Pixel::default(); 960 * 620];
                assert!(window.draw_if_needed(|renderer| {
                    renderer.render(&mut pixels, 960);
                }));
                let mut file = std::io::BufWriter::new(
                    std::fs::File::create(dir.join(format!("{label}-{name}.ppm"))).unwrap(),
                );
                writeln!(file, "P6\n960 620\n255").unwrap();
                for Rgb8Pixel { r, g, b } in pixels {
                    file.write_all(&[r, g, b]).unwrap();
                }
            }
        }
        ui.hide().unwrap();
    }

    #[test]
    fn restored_window_is_opaque_and_repaints_the_entire_reused_buffer() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        let size = PhysicalSize::new(960, 620);
        window.set_size(size);
        ui.show().unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inner = i_slint_core::window::WindowInner::from_pub(ui.window());
        let item = inner.window_item().unwrap();
        for (theme_id, variants) in [2, 2, 3].into_iter().enumerate() {
            for variant in 0..variants {
                for accent in 0..3 {
                    let settings = config::Config {
                        theme: theme_id,
                        variant,
                        accent,
                        ..Default::default()
                    };
                    theme::apply(&ui, &settings, assets, false);
                    for (presets, installing) in [(false, false), (true, false), (true, true)] {
                        ui.set_show_presets(presets);
                        ui.set_installing_cable(installing);
                        assert!(item.as_pin_ref().background().is_opaque());
                        invalidate_restored_window(&ui);
                        assert!(item.as_pin_ref().background().is_opaque());
                    }
                }
            }
        }

        let mut pixels = vec![Rgb8Pixel::default(); (size.width * size.height) as usize];
        assert!(window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, size.width as usize);
        }));
        let before = pixels.clone();
        invalidate_restored_window(&ui);
        assert!(window.draw_if_needed(|renderer| {
            let region = renderer.render(&mut pixels, size.width as usize);
            let bounds = region.bounding_box_size();
            assert_eq!((bounds.width, bounds.height), (size.width, size.height));
        }));
        assert!(
            pixels == before,
            "La invalidación no debe cambiar los píxeles"
        );
        ui.hide().unwrap();
    }

    #[test]
    fn eq_flat_zeroes_every_band() {
        use crate::presets::Kind;

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let index = state
            .borrow()
            .presets
            .entries(Kind::Eq)
            .iter()
            .position(|preset| preset.name() == "Rock")
            .unwrap() as i32
            + 1;
        ui.invoke_select_preset(0, index);
        assert_eq!(
            state.borrow().config.dsp.eq_gain,
            [5.0, 2.0, -2.0, 3.0, 5.0]
        );
        ui.invoke_eq_flat();
        assert_eq!(state.borrow().config.dsp.eq_gain, [0.0; 5]);
        let values = ui.get_band_values();
        for band in 0..5 {
            assert_eq!(slint::Model::row_data(&values, band), Some(0.0));
        }
        assert_eq!(ui.get_eq_preset_index(), 0, "queda como Personalizado");
        assert_eq!(ui.get_eq_preset_status().as_str(), "Modificado");
    }

    /// Capturas de la sección EQ con un preset de música aplicado.
    /// MICFORGE_TEST_PREVIEW_DIR/eq contiene los PPM.
    #[test]
    fn captures_eq_section_with_music_preset() {
        use crate::presets::Kind;

        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        let state = test_state(&ui);
        attach(&ui, state.clone(), Rc::new(Timer::default()));
        let Some(dir) = std::env::var_os("MICFORGE_TEST_PREVIEW_DIR")
            .map(PathBuf::from)
            .map(|dir| dir.join("eq"))
        else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        ui.show().unwrap();
        let index = state
            .borrow()
            .presets
            .entries(Kind::Eq)
            .iter()
            .position(|preset| preset.name() == "Rock")
            .unwrap() as i32
            + 1;
        ui.invoke_select_preset(0, index);
        ui.set_inputs(strings(["Micrófono USB"]));
        ui.set_cables(strings(["CABLE Input (VB-Audio)"]));
        let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
        let settings = state.borrow().config.clone();
        let cases = [
            ("aura-pizarra", 0usize, 0usize),
            ("cyber-night-city", 1, 0),
            ("gamer-rgb", 2, 0),
        ];
        use std::io::Write as _;
        let save = |pixels: &[Rgb8Pixel], label: &str, width: u32, height: u32| {
            let path = dir.join(format!("eq-{label}-{width}x{height}.ppm"));
            let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            writeln!(file, "P6\n{width} {height}\n255").unwrap();
            for &Rgb8Pixel { r, g, b } in pixels {
                file.write_all(&[r, g, b]).unwrap();
            }
        };
        let draw = |window: &MinimalSoftwareWindow, width: u32, height: u32| {
            let mut pixels = vec![Rgb8Pixel::default(); width as usize * height as usize];
            slint::platform::update_timers_and_animations();
            assert!(window.draw_if_needed(|renderer| {
                renderer.render(&mut pixels, width as usize);
            }));
            pixels
        };
        for (name, theme_id, variant) in cases {
            let config = config::Config {
                theme: theme_id,
                variant,
                ..settings.clone()
            };
            theme::apply(&ui, &config, assets, true);
            {
                let mut state = state.borrow_mut();
                state.config.theme = theme_id;
                state.config.variant = variant;
                state.refresh_presets(&ui);
            }
            eq_display(&ui, &config.dsp);
            for (width, height) in [(960u32, 620u32), (1093, 614)] {
                window.set_size(PhysicalSize::new(width, height));
                let pixels = draw(&window, width, height);
                save(&pixels, name, width, height);

                ui.invoke_stage_changed(3, false);
                let pixels = draw(&window, width, height);
                save(&pixels, &format!("{name}-eq-off"), width, height);
                ui.invoke_stage_changed(3, true);

                let dropdown = ui.global::<Dropdown>();
                dropdown.set_model(ui.get_eq_presets());
                dropdown.set_owner(6);
                dropdown.set_current_index(ui.get_eq_preset_index());
                dropdown.set_highlighted(ui.get_eq_preset_index());
                dropdown.set_anchor_x(26.0);
                dropdown.set_anchor_y(146.0);
                dropdown.set_anchor_w(300.0);
                dropdown.set_anchor_h(33.0);
                dropdown.set_window_w(width as f32);
                dropdown.set_window_h(height as f32);
                dropdown.set_open(true);
                let pixels = draw(&window, width, height);
                save(&pixels, &format!("{name}-dropdown"), width, height);
                dropdown.set_open(false);
            }
        }
        ui.hide().unwrap();
    }
}
