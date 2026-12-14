use super::{eq_display, show_dynamics, strings, State, Studio};
use crate::presets::{self, Kind, Preset, Selection};
use slint::Model;
use std::path::Path;

/// Etiquetas solo de visualización: las claves guardadas no cambian.
fn display_label(kind: Kind, name: &str, theme: usize, variant: usize) -> String {
    if theme != 1 || (name == "Personalizado" && !matches!(kind, Kind::Mic)) {
        if name == "Personalizado" && theme == 1 && variant == 1 {
            return "カスタム // CUSTOM".into();
        }
        return name.to_string();
    }
    let upper = match (kind, name) {
        (Kind::Eq, "Plano") => "FLAT // BYPASS",
        (Kind::Eq, "Voz clara") => "CLEAR COMMS",
        (Kind::Eq, "Streaming cálido") => "WARM STREAM",
        (Kind::Eq, "Podcast/locución") => "BROADCAST",
        (Kind::Eq, "Micrófono oscuro o apagado") => "DULL MIC FIX",
        (Kind::Eq, "Laptop/auriculares") => "LAPTOP FIX",
        (Kind::Eq, "Competitivo") => "COMBAT COMMS",
        (Kind::Eq, "Reducir sibilancia") => "DE-ESSER",
        (Kind::Eq, "Voz grave (radio)") => "RADIO VOICE",
        (Kind::Eq, "Presencia") => "PRESENCE",
        (Kind::Eq, "Bass Boost") => "BASS BOOST",
        (Kind::Eq, "Treble Boost") => "TREBLE BOOST",
        (Kind::Eq, "Rock") => "ROCK // LIVE",
        (Kind::Eq, "Pop") => "POP // SYNTH",
        (Kind::Eq, "Hip-Hop") => "HIP-HOP // BEAT",
        (Kind::Eq, "Electrónica") => "ELECTRO // CLUB",
        (Kind::Eq, "Jazz") => "JAZZ // CLUB",
        (Kind::Eq, "Clásica") => "CLASSICAL",
        (Kind::Eq, "Loudness") => "LOUDNESS",
        (Kind::Eq, "Voz en música") => "VOX IN MUSIC",
        (Kind::Mic, "Personalizado") => "CUSTOM",
        (Kind::Mic, "Mic bajo (boost)") => "LOW MIC BOOST",
        (Kind::Mic, "Dinámico") => "DYNAMIC MIC",
        (Kind::Mic, "Condensador USB") => "USB CONDENSER",
        (Kind::Mic, "Auriculares/headset") => "HEADSET",
        (Kind::Mic, "Laptop integrado") => "LAPTOP MIC",
        (Kind::Mic, "Streaming") => "STREAMING",
        (Kind::Mic, "Sala ruidosa") => "NOISY ROOM",
        _ => name,
    };
    if variant == 1 {
        match upper {
            "CUSTOM" => "カスタム // CUSTOM".into(),
            "COMBAT COMMS" => "コンバット // COMBAT COMMS".into(),
            "LAPTOP MIC" => "ラップトップマイク // LAPTOP MIC".into(),
            "LOW MIC BOOST" => "ローマイク // LOW MIC BOOST".into(),
            other => other.to_string(),
        }
    } else {
        upper.to_string()
    }
}

impl State {
    fn selection(&self, kind: Kind) -> &Selection {
        match kind {
            Kind::Eq => &self.config.eq_preset,
            Kind::Mic => &self.config.mic_preset,
        }
    }

    fn selection_mut(&mut self, kind: Kind) -> &mut Selection {
        match kind {
            Kind::Eq => &mut self.config.eq_preset,
            Kind::Mic => &mut self.config.mic_preset,
        }
    }

    /// Valores ya calculados de los selectores de presets: se calculan con
    /// el estado prestado y se pintan al soltarlo (los setters pueden
    /// reentrar en callbacks de forma síncrona).
    pub(super) fn presets_view(&self, ui: &Studio) -> PresetsView {
        let mut view = PresetsView::default();
        for kind in [Kind::Eq, Kind::Mic] {
            let entries = self.presets.entries(kind);
            let selection = self.selection(kind);
            let user = selection
                .name
                .as_deref()
                .is_some_and(|name| self.presets.user(kind, name).is_some());
            let index = if selection.modified && !user {
                0
            } else {
                entries
                    .iter()
                    .position(|p| Some(p.name()) == selection.name.as_deref())
                    .map_or(0, |i| i as i32 + 1)
            };
            let label = |name| display_label(kind, name, self.config.theme, self.config.variant);
            let names = strings(
                std::iter::once(label("Personalizado")).chain(entries.iter().map(|preset| {
                    let name = preset.name();
                    if self.presets.user(kind, name).is_some() {
                        return name.to_owned();
                    }
                    let title = label(name);
                    if kind != Kind::Eq || name == "Plano" {
                        title
                    } else if presets::is_music_eq(name) {
                        format!("Música · {title}")
                    } else {
                        format!("Voz · {title}")
                    }
                })),
            );
            let state = if selection.modified { "Modificado" } else { "" };
            match kind {
                Kind::Eq => {
                    view.eq_presets = names;
                    view.eq_index = index;
                    view.eq_status = state.into();
                }
                Kind::Mic => {
                    view.mic_presets = names;
                    view.mic_index = index;
                    view.mic_status = state.into();
                }
            }
        }
        let kind = kind_from_ui(ui.get_manage_kind());
        let selected = self.selection(kind).name.as_deref();
        view.manage_user = selected.is_some_and(|name| self.presets.user(kind, name).is_some());
        view.manage_saved = selected.is_some();
        view.manage_writable = self.presets_writable;
        view.manage_modified = self.selection(kind).modified;
        view
    }

    pub(super) fn refresh_presets(&self, ui: &Studio) {
        let view = self.presets_view(ui);
        render_presets(ui, &view);
    }

    pub(super) fn mark_preset_modified(&mut self, ui: &Studio, kind: Kind) {
        let coupled = kind == Kind::Eq
            && self
                .config
                .mic_preset
                .name
                .as_deref()
                .and_then(|name| self.presets.find(Kind::Mic, name))
                .is_some_and(|p| p.includes_eq());
        if self.selection(kind).modified && (!coupled || self.config.mic_preset.modified) {
            return;
        }
        self.selection_mut(kind).modified = true;
        if coupled {
            self.config.mic_preset.modified = true;
        }
        self.refresh_presets(ui);
    }

    pub(super) fn choose_preset(&mut self, ui: &Studio, group: i32, index: i32) {
        ui.set_manage_pending(0);
        ui.set_manage_message("".into());
        let kind = kind_from_ui(group);
        if index == 0 {
            *self.selection_mut(kind) = Selection::default();
            self.refresh_presets(ui);
            self.touch();
        } else if let Some(preset) = self.presets.entries(kind).get((index - 1) as usize) {
            self.apply_preset(ui, preset);
        }
        if kind == Kind::Mic {
            self.sync_manage_eq(ui);
        }
    }

    fn apply_preset(&mut self, ui: &Studio, preset: &Preset) {
        let previous_eq = self.config.dsp.eq_gain;
        preset.apply(&mut self.config.dsp);
        let kind = preset.kind();
        let includes_eq = kind == Kind::Mic && preset.includes_eq();
        if includes_eq {
            let name = self
                .presets
                .entries(Kind::Eq)
                .into_iter()
                .find_map(|p| match p {
                    Preset::Eq(p) if p.gain == self.config.dsp.eq_gain => Some(p.name),
                    _ => None,
                });
            self.config.eq_preset = Selection {
                name,
                modified: false,
            };
        } else if kind == Kind::Eq && previous_eq != self.config.dsp.eq_gain {
            self.mark_preset_modified(ui, Kind::Eq);
        }
        *self.selection_mut(kind) = Selection {
            name: Some(preset.name().into()),
            modified: false,
        };
        let dsp = &self.config.dsp;
        self.params.apply_dsp(dsp);
        for (i, gain) in dsp.eq_gain.into_iter().enumerate() {
            ui.get_band_values().set_row_data(i, gain);
        }
        show_dynamics(ui, dsp);
        eq_display(ui, dsp);
        ui.set_gate_threshold(dsp.gate_open);
        ui.set_denoise_percent(dsp.denoise_strength * 100.0);
        self.show_extra(ui);
        self.refresh_presets(ui);
        self.touch();
        let suffix = if includes_eq { " (incluye EQ)" } else { "" };
        ui.set_status(format!("Preset aplicado: {}{suffix}", preset.name()).into());
    }

    pub(super) fn sync_manage_eq(&self, ui: &Studio) {
        let has_eq = self
            .config
            .mic_preset
            .name
            .as_deref()
            .and_then(|name| self.presets.find(Kind::Mic, name))
            .is_some_and(|p| p.includes_eq());
        ui.set_manage_eq(has_eq);
    }

    pub(super) fn show_extra(&self, ui: &Studio) {
        let dsp = &self.config.dsp;
        ui.set_mic_extra(slint::ModelRc::from([
            dsp.high_pass_hz,
            dsp.gate_close,
            dsp.makeup,
            dsp.ceiling,
        ]));
    }

    pub(super) fn edit_extra(&mut self, ui: &Studio, index: i32, value: f32) {
        let dsp = &mut self.config.dsp;
        match index {
            0 => dsp.high_pass_hz = value,
            1 => dsp.gate_close = value,
            2 => dsp.makeup = value,
            3 => dsp.ceiling = value,
            _ => return,
        }
        crate::dsp::sanitize(dsp);
        self.params.apply_dsp(dsp);
        ui.get_mic_extra().set_row_data(
            index as usize,
            [dsp.high_pass_hz, dsp.gate_close, dsp.makeup, dsp.ceiling][index as usize],
        );
        self.mark_preset_modified(ui, Kind::Mic);
        self.touch();
    }

    pub(super) fn preset_action(
        &mut self,
        ui: &Studio,
        action: i32,
        confirmed: bool,
    ) -> Result<(), String> {
        let kind = kind_from_ui(ui.get_manage_kind());
        let selected = self.selection(kind).name.clone();
        let current = selected.as_deref().unwrap_or("");
        let name = ui.get_manage_name().trim().to_owned();
        let include_eq = ui.get_manage_eq();
        if action == 6 {
            let source = selected
                .as_deref()
                .and_then(|name| self.presets.find(kind, name))
                .filter(|p| self.presets.user(kind, p.name()).is_none())
                .or_else(|| self.presets.entries(kind).into_iter().next())
                .ok_or("No hay presets de fábrica.")?;
            self.apply_preset(ui, &source);
            return Ok(());
        }
        if action == 8 {
            let preset = self
                .presets
                .find(kind, current)
                .ok_or("Elige un preset guardado para exportarlo.")?;
            return presets::export(toml_path(ui.get_manage_path().as_str())?, &preset, false);
        }
        if !self.presets_writable {
            return Err("presets.toml está protegido porque no se pudo cargar. Conserva una copia y corrige el archivo antes de volver a abrir MicForge.".into());
        }

        let duplicate = self.presets.user(kind, &name).is_some();
        if !confirmed
            && (action == 5
                || (matches!(action, 1 | 4) && duplicate)
                || (action == 3 && duplicate && !name.eq_ignore_ascii_case(current)))
        {
            ui.set_manage_pending(action);
            ui.set_manage_message(
                if action == 5 {
                    format!("¿Eliminar «{current}»?")
                } else {
                    format!("¿Sobrescribir «{name}»?")
                }
                .into(),
            );
            return Ok(());
        }

        let mut next = self.presets.clone();
        let mut new_selection = None;
        let mut apply_import = None;
        match action {
            1 => {
                next.put(
                    Preset::capture(kind, name.clone(), &self.config.dsp, include_eq),
                    confirmed,
                )?;
                new_selection = Some(name);
            }
            2 => {
                let old = next
                    .user(kind, current)
                    .ok_or("Elige un preset de usuario.")?;
                let name = old.name().to_owned();
                next.put(
                    Preset::capture(kind, name.clone(), &self.config.dsp, include_eq),
                    true,
                )?;
                new_selection = Some(name);
            }
            3 => {
                next.rename(kind, current, name.clone(), confirmed)?;
                self.commit_presets(next)?;
                self.selection_mut(kind).name = Some(name);
                self.refresh_presets(ui);
                self.touch();
                return Ok(());
            }
            4 => {
                let mut copy = self
                    .presets
                    .find(kind, current)
                    .ok_or("Elige un preset guardado para duplicarlo.")?;
                copy.rename(name);
                next.put(copy, confirmed)?;
            }
            5 if confirmed => {
                next.remove(kind, current)?;
            }
            7 => {
                let imported = presets::import(toml_path(ui.get_manage_path().as_str())?)?;
                if imported.kind() != kind {
                    return Err("El archivo corresponde al otro tipo de preset.".into());
                }
                next.put(imported.clone(), false)?;
                apply_import = Some(imported);
            }
            _ => return Err("Acción de presets desconocida.".into()),
        }
        self.commit_presets(next)?;
        if let Some(name) = new_selection {
            *self.selection_mut(kind) = Selection {
                name: Some(name),
                modified: false,
            };
        }
        if let Some(preset) = apply_import {
            self.apply_preset(ui, &preset);
        }
        self.presets.reconcile(Kind::Eq, &mut self.config.eq_preset);
        self.presets
            .reconcile(Kind::Mic, &mut self.config.mic_preset);
        self.refresh_presets(ui);
        self.touch();
        Ok(())
    }

    fn commit_presets(&mut self, next: presets::Store) -> Result<(), String> {
        next.save(&self.path.with_file_name("presets.toml"))?;
        self.presets = next;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct PresetsView {
    eq_presets: slint::ModelRc<slint::SharedString>,
    eq_index: i32,
    eq_status: String,
    mic_presets: slint::ModelRc<slint::SharedString>,
    mic_index: i32,
    mic_status: String,
    manage_user: bool,
    manage_saved: bool,
    manage_writable: bool,
    manage_modified: bool,
}

/// Pinta una [`PresetsView`] ya calculada (sin retener préstamos del estado).
pub(super) fn render_presets(ui: &Studio, view: &PresetsView) {
    ui.set_eq_presets(view.eq_presets.clone());
    ui.set_eq_preset_index(view.eq_index);
    ui.set_eq_preset_status(view.eq_status.clone().into());
    ui.set_mic_presets(view.mic_presets.clone());
    ui.set_mic_preset_index(view.mic_index);
    ui.set_mic_preset_status(view.mic_status.clone().into());
    ui.set_manage_user(view.manage_user);
    ui.set_manage_saved(view.manage_saved);
    ui.set_manage_writable(view.manage_writable);
    ui.set_manage_modified(view.manage_modified);
}

fn kind_from_ui(group: i32) -> Kind {
    if group == 0 {
        Kind::Eq
    } else {
        Kind::Mic
    }
}

fn toml_path(text: &str) -> Result<&Path, String> {
    let path = Path::new(text.trim());
    if !path.is_absolute()
        || !path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
    {
        return Err("Escribe una ruta absoluta a un archivo .toml.".into());
    }
    Ok(path)
}
