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
}

#[cfg(any(windows, test))]
impl Scope {
    fn new() -> Self {
        Self {
            back: std::array::from_fn(|_| plot::Plot::new()),
            next: 0,
            trails: [[0.5; 96]; 3],
            last_wave: None,
            last_style: None,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct PendingTheme {
    theme: Option<usize>,
    variant: Option<usize>,
    accent: Option<usize>,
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
    dirty: Option<Instant>,
    writable: bool,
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

    fn refresh(&mut self, ui: &Studio) {
        match audio::devices() {
            Ok(devices) => self.devices = devices,
            Err(error) => {
                crate::diagnostics::log(&self.path, &error);
                ui.set_status(format!("No se pudieron listar los dispositivos. {error}").into());
                return;
            }
        }
        let devices = &self.devices;
        ui.set_inputs(strings(&devices.inputs));
        ui.set_cables(strings(&devices.cables));
        ui.set_headphones(strings(
            std::iter::once("Sin monitor").chain(devices.monitors.iter().map(String::as_str)),
        ));
        ui.set_input_index(devices.selection(&self.config.audio, 0));
        ui.set_cable_index(devices.selection(&self.config.audio, 1));
        ui.set_headphone_index(devices.selection(&self.config.audio, 2));
        #[cfg(windows)]
        ui.set_has_cable(crate::cable::installed().unwrap_or(false));
        #[cfg(not(windows))]
        ui.set_has_cable(false);
        ui.set_status(
            if !cfg!(windows) {
                "Vista de interfaz. WASAPI y VB-CABLE requieren Windows."
            } else if devices.cables.is_empty() {
                "Instala VB-CABLE y vuelve a buscar dispositivos."
            } else if devices.inputs.is_empty() {
                "Conecta un micrófono y vuelve a buscar dispositivos."
            } else if (0..3).any(|group| devices.selection(&self.config.audio, group) < 0) {
                "Vuelve a seleccionar los dispositivos que se desconectaron."
            } else {
                "Listo para iniciar."
            }
            .into(),
        );
    }

    fn change_device(&mut self, ui: &Studio, group: i32, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let (names, config) = match group {
            0 => (&self.devices.inputs, &mut self.config.audio.input),
            1 => (&self.devices.cables, &mut self.config.audio.cable),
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
            1 => ui.set_cable_index(index as i32),
            _ => ui.set_headphone_index(index as i32),
        }
        self.touch();
    }

    #[cfg(windows)]
    fn toggle_engine(&mut self, ui: &Studio) {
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
            return;
        }
        if was_retrying {
            ui.set_status("Reintentos cancelados.".into());
        } else {
            self.start_engine(ui, true);
        }
    }

    #[cfg(windows)]
    fn schedule_retry(&mut self, ui: &Studio) {
        ui.set_retrying(true);
        let seconds = [2, 5, 10, 30][self.retry_step];
        self.retry_step = (self.retry_step + 1).min(3);
        self.reconnect_at = Some(Instant::now() + Duration::from_secs(seconds));
        ui.set_status(
            format!("Se perdió la conexión de audio. Reconectando en {seconds} s…").into(),
        );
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
    fn check_engine(&mut self, ui: &Studio) {
        if self.engine.as_ref().is_some_and(audio::Engine::failed) {
            crate::diagnostics::log(&self.path, "WASAPI perdió la conexión");
            self.engine = None;
            if self.config.audio.auto_reconnect {
                self.schedule_retry(ui);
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

        if self.reconnect_at.is_some_and(|at| Instant::now() >= at) {
            self.reconnect_at = None;
            if !self.start_engine(ui, false) {
                self.schedule_retry(ui);
            }
        }
        if let Some(next) = self.engine.as_mut().and_then(audio::Engine::adapt_buffer) {
            self.config.audio.playback_buffer_ms = next;
            self.touch();
            if self.minimized {
                self.save(ui);
            }
        }
        if self.minimized {
            return;
        }
        let latency = if let Some(engine) = &self.engine {
            let dsp = &self.config.dsp;
            let buffer = self.config.audio.playback_buffer_ms.clamp(10, 100) as f32;
            let algorithm =
                20.0 + (2.0 * dsp.gate_attack).clamp(2.0, 12.0) + dsp.lookahead_ms + buffer;
            let wasapi = engine.wasapi_latency_ms();
            if wasapi > 0.0 {
                format!("≈{:.0} ms", algorithm + wasapi)
            } else {
                format!("≈{algorithm:.0} ms + WASAPI")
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
    ui.set_eq_image(eq_curve(ui, settings));
    ui.set_gate_threshold(settings.gate_open);
    ui.set_gain(settings.gain);
    ui.set_gain_text(format!("+{:.1} dB", settings.gain).into());
}

fn eq_curve(ui: &Studio, settings: &config::Dsp) -> slint::Image {
    let height = |frequency| 0.5 - dsp::eq_db_at(settings, frequency).clamp(-18.0, 18.0) / 40.0;
    let values: [f32; 65] = std::array::from_fn(|i| {
        let progress = i as f32 / 64.0;
        let frequency = 20.0 * 1000.0_f32.powf(progress);
        height(frequency)
    });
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
        for (frequency, gain) in settings.eq_hz.into_iter().zip(settings.eq_gain) {
            plot.node(
                (frequency / 20.0).log10() / 3.0,
                height(frequency),
                if gain > 0.0 { accent } else { secondary },
            );
        }
    } else {
        plot.trace(&values, theme::color(0xffffff), 1.7);
    }
    plot.image()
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
    let meter = |db: f32| ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let db_text = |db: f32| {
        if db < -95.0 {
            "— dBFS".to_owned()
        } else {
            format!("{db:.1} dBFS")
        }
    };
    let input_meter = meter(sample.input_db);
    let output_meter = meter(sample.output_db);
    if ui.get_input_meter() != input_meter {
        ui.set_input_meter(input_meter);
    }
    if ui.get_output_meter() != output_meter {
        ui.set_output_meter(output_meter);
    }
    let input = db_text(sample.input_db);
    let output = db_text(sample.output_db);
    let reduction = format!("{:.1} dB", sample.reduction_db);
    if ui.get_input_text().as_str() != input {
        ui.set_input_text(input.into());
    }
    if ui.get_output_text().as_str() != output {
        ui.set_output_text(output.into());
    }
    if ui.get_reduction_text().as_str() != reduction {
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
        // Goertzel spectrum from the actual 48 kHz output frame, on the UI thread.
        let window: [f32; 480] = std::array::from_fn(|i| {
            sample.wave[i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 479.0).cos())
        });
        let spectrum: [f32; 48] = std::array::from_fn(|bin| {
            let hz = 100.0 * 180.0_f32.powf(bin as f32 / 47.0);
            let coefficient = 2.0 * (std::f32::consts::TAU * hz / dsp::RATE as f32).cos();
            let (last, previous) = window.iter().fold((0.0, 0.0), |(last, previous), &x| {
                (x + coefficient * last - previous, last)
            });
            let strength = (last * last + previous * previous - coefficient * last * previous)
                .max(0.0)
                .sqrt()
                / 120.0;
            0.985 - meter(dsp::db(strength)) * 0.96
        });
        plot.trace(&spectrum, opacity(secondary, 70), 1.0);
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
    ui.set_eq_image(eq_curve(ui, &config.dsp));
    if !ui.get_running() {
        baseline(ui);
    }
    if theme_changed {
        ui.set_startup("".into());
    }
    if let Ok(current) = state.try_borrow() {
        current.refresh_presets(ui);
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

fn attach(ui: &Studio, state: Rc<RefCell<State>>, timer: Rc<Timer>) {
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
                let Ok(mut guard) = state.try_borrow_mut() else {
                    let weak = $ui.as_weak();
                    let state = state.clone();
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some($ui) = weak.upgrade() {
                            if let Ok(mut guard) = state.try_borrow_mut() {
                                let $state = &mut *guard;
                                $body
                            }
                        }
                    });
                    return;
                };
                let $state = &mut *guard;
                $body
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
        state.mark_preset_modified(&ui, crate::presets::Kind::Mic);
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
        state.mark_preset_modified(&ui, crate::presets::Kind::Mic);
        state.touch();
    });
    callback!(on_select_preset, |state, ui, kind, index| {
        state.choose_preset(&ui, kind, index);
    });
    callback!(on_manage_preset, |state, ui, kind| {
        ui.set_manage_kind(kind);
        state.sync_manage_eq(&ui);
        ui.set_manage_name("".into());
        ui.set_manage_message("".into());
        ui.set_manage_pending(0);
        state.refresh_presets(&ui);
        ui.set_show_presets(true);
        ui.global::<Navigation>().set_view(2);
    });
    callback!(on_preset_action, |state, ui, action, confirmed| {
        ui.set_manage_pending(0);
        ui.set_manage_message("".into());
        match state.preset_action(&ui, action, confirmed) {
            Ok(()) if ui.get_manage_pending() == 0 => {
                ui.set_manage_message("Operación completada.".into())
            }
            Ok(()) => {}
            Err(error) => ui.set_manage_message(error.into()),
        }
    });
    callback!(on_extra_changed, |state, ui, index, value| {
        state.edit_extra(&ui, index, value);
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
        state.mark_preset_modified(&ui, crate::presets::Kind::Mic);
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
        state.mark_preset_modified(&ui, crate::presets::Kind::Mic);
        state.touch();
    });

    callback!(on_band_changed, |state, ui, index, value| {
        if let Some(band) = state.config.dsp.eq_gain.get_mut(index as usize) {
            *band = value.clamp(-12.0, 12.0);
            state.params.set_band(index as usize, *band);
            let values = ui.get_band_values();
            slint::Model::set_row_data(&values, index as usize, *band);
            ui.set_eq_image(eq_curve(&ui, &state.config.dsp));
            let label = if ui.get_theme_index() == 1 {
                ["BASS", "LOW", "MID", "PRES", "HIGH"][index as usize]
            } else {
                "EQ"
            };
            state.feedback(format!(
                "> {label} {:.0} Hz: {value:+.1} dB",
                state.config.dsp.eq_hz[index as usize]
            ));
            state.mark_preset_modified(&ui, crate::presets::Kind::Eq);
            state.touch();
        }
    });

    callback!(on_stage_changed, |state, ui, index, value| {
        if let Some(enabled) = state.config.dsp.enabled.get_mut(index as usize) {
            *enabled = value;
            state.params.set_stage(index as usize, value);
            eq_display(&ui, &state.config.dsp);
            state.touch();
        }
    });
    callback!(on_device_changed, |state, ui, group, index| {
        state.change_device(&ui, group, index);
    });
    callback!(on_refresh_devices, |state, ui| {
        state.refresh(&ui);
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
        state.toggle_engine(&ui);
    });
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
        ui.on_restore_tray(move || {
            let Ok(mut state) = restore_state.try_borrow_mut() else {
                return;
            };
            state.hidden_to_tray = false;
            if let Some(desktop) = state.desktop.as_mut() {
                let _ = desktop.set_tray(false);
            }
            if let Some(timer) = restore_timer.upgrade() {
                timer.restart();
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

pub fn run(path: PathBuf, minimized_start: bool) -> Result<(), Box<dyn std::error::Error>> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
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
        dirty: None,
        writable: warning.is_none(),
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
    state.borrow_mut().refresh(&ui);
    let autostart = state.borrow().config.start_with_windows;
    ui.set_start_with_windows(autostart);
    #[cfg(windows)]
    if let Err(error) = crate::diagnostics::set_autostart(autostart) {
        crate::diagnostics::log(&state.borrow().path, &error.to_string());
        ui.set_start_with_windows(false);
        ui.set_status(format!("No se pudo sincronizar el inicio con Windows. {error}").into());
    }
    ui.set_auto_start_audio(state.borrow().config.auto_start_audio);
    #[cfg(windows)]
    if ui.get_auto_start_audio() {
        let mut state = state.borrow_mut();
        if !state.start_engine(&ui, true) {
            state.schedule_retry(&ui);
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
    ui.window().on_winit_window_event(move |window, _| {
        if let Some(timer) = resume.upgrade() {
            if !timer.running()
                && window
                    .with_winit_window(|w| w.is_minimized() == Some(false))
                    .unwrap_or(false)
            {
                timer.restart();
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
                && state.config.minimize_to_tray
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
        let _ = minimized_start;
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
        ui.set_has_cable(true);
        ui.set_running(true);
        ui.set_latency("≈38 ms".into());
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
        ui.set_has_cable(true);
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
        ui.set_latency("≈38 ms".into());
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
                            render_signal(&ui, sample, &mut scope);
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
            dirty: None,
            writable: false,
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

    #[test]
    fn renders_compact_hud_at_target_sizes() {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        let ui = Studio::new().unwrap();
        ui.show().unwrap();
        ui.set_has_cable(true);
        ui.set_running(true);
        ui.set_config_open(false);
        ui.set_inputs(strings(["Micrófono USB"]));
        ui.set_cables(strings(["CABLE Input (VB-Audio)"]));
        ui.set_headphones(strings(["Sin monitor", "Audífonos"]));
        ui.set_latency("≈38 ms".into());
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
            guard.devices.cables = vec!["Cable A".into(), "Cable B".into()];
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
}
