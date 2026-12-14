#[cfg(any(windows, test))]
mod buffer;
#[cfg(windows)]
pub mod probe;
use crate::config::Audio;
#[cfg(any(windows, test))]
pub(crate) use buffer::Change;

#[cfg(not(windows))]
pub const GUIDE: &str = "https://vb-audio.com/Cable/";

fn strip_number(text: &str) -> &str {
    match text.split_once("- ") {
        Some((number, rest))
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) =>
        {
            rest.trim_start()
        }
        _ => text,
    }
}

/// Nombre canónico de un endpoint: minúsculas, sin la numeración "N- " que
/// Windows antepone para distinguir conexiones y sin el sufijo del cable
/// virtual. Compartido por la detección de cable y por el `Device:` de música.
pub(crate) fn normalize_endpoint(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    let text = match lower.find(" (vb-audio") {
        Some(index) if lower.ends_with(')') => lower[..index].trim_end(),
        _ => lower.as_str(),
    };
    match text.rsplit_once(" (") {
        Some((device, rest)) if rest.ends_with(')') => {
            let connection = &rest[..rest.len() - 1];
            format!("{} ({})", strip_number(device), strip_number(connection))
        }
        _ => strip_number(text).to_owned(),
    }
}

pub(crate) fn virtual_endpoint(name: &str, playback: bool) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let normalized = normalize_endpoint(name);
    let label = normalized.split(" (").next().unwrap_or(&normalized).trim();
    let labels: &[&str] = if playback {
        &[
            "cable input",
            "cable-a input",
            "cable-b input",
            "cable in 16ch",
            "hi-fi cable input",
        ]
    } else {
        &[
            "cable output",
            "cable-a output",
            "cable-b output",
            "cable out 16ch",
            "hi-fi cable output",
        ]
    };
    let direction = if playback { "input" } else { "output" };
    labels.contains(&label) || (lower.contains("vb-audio") && lower.contains(direction))
}

/// Key shared by a virtual render and its recording counterpart.
fn pair_key(name: &str, playback: bool) -> Option<String> {
    if !virtual_endpoint(name, playback) {
        return None;
    }
    let normalized = normalize_endpoint(name);
    let label = normalized.split(" (").next().unwrap_or(&normalized).trim();
    let base = match label {
        "cable input" | "cable output" => "cable",
        "cable in 16ch" | "cable out 16ch" => "cable 16ch",
        _ => label
            .strip_suffix(" input")
            .or_else(|| label.strip_suffix(" output"))?,
    };
    Some(base.trim().to_owned())
}

#[derive(Default, PartialEq, Eq)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub cables: Vec<String>,
    /// Active virtual recording endpoints (CABLE Output, CABLE Out 16ch, ...).
    pub captures: Vec<String>,
    pub monitors: Vec<String>,
    pub default_input: Option<String>,
}

impl Devices {
    /// Recording endpoint that receives what MicForge writes to `render`.
    pub fn capture_for(&self, render: &str) -> Option<&str> {
        let key = pair_key(render, true)?;
        self.captures
            .iter()
            .find(|capture| pair_key(capture, false).as_deref() == Some(key.as_str()))
            .map(String::as_str)
    }

    /// First render with a live recording pair; CABLE Input wins over the 16ch variant.
    pub fn preferred_cable(&self) -> Option<&String> {
        self.cables
            .iter()
            .filter(|name| self.capture_for(name).is_some())
            .min_by_key(|name| {
                (
                    pair_key(name, true).as_deref() != Some("cable"),
                    name.as_str(),
                )
            })
    }

    pub fn selected_output(&self, config: &Audio) -> Option<&str> {
        let name = if config.cable.is_empty() {
            self.cables.first()?
        } else {
            &config.cable
        };
        let input = if config.input.is_empty() {
            self.default_input.as_ref().or_else(|| self.inputs.first())
        } else {
            Some(&config.input)
        };
        let mut matches = self
            .cables
            .iter()
            .chain(&self.monitors)
            .filter(|item| *item == name);
        let selected = matches.next()?;
        (matches.next().is_none()
            && !input.is_some_and(|input| name.eq_ignore_ascii_case(input))
            && !name.eq_ignore_ascii_case(&config.monitor_device))
        .then_some(selected.as_str())
    }

    pub fn selection(&self, config: &Audio, group: usize) -> i32 {
        let (items, name, extra) = match group {
            0 => (&self.inputs, &config.input, 0),
            1 => (&self.cables, &config.cable, 0),
            _ => (&self.monitors, &config.monitor_device, 1),
        };
        if name.is_empty() {
            return if group == 0 {
                self.default_input
                    .as_ref()
                    .and_then(|name| items.iter().position(|item| item == name))
                    .map_or(0, |index| index as i32)
            } else {
                0
            };
        }
        items
            .iter()
            .position(|item| item == name)
            .map_or(-1, |index| (index + extra) as i32)
    }
}

#[cfg(any(windows, test))]
mod drift;
#[cfg(windows)]
mod priority;
#[cfg(any(windows, test))]
mod resample;
#[cfg(windows)]
mod wasapi;
#[cfg(windows)]
pub use wasapi::*;

#[cfg(not(windows))]
pub fn devices() -> Result<Devices, String> {
    Ok(Devices::default())
}

#[cfg(not(windows))]
pub fn default_output_name() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn open_guide() -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(GUIDE)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_cable_endpoints_without_matching_a_microphone() {
        assert!(virtual_endpoint("CABLE-A Input (VB-Audio)", true));
        assert!(virtual_endpoint("CABLE-B Output (VB-Audio)", false));
        assert!(virtual_endpoint("CABLE In 16ch (VB-Audio)", true));
        assert!(!virtual_endpoint("Micrófono (CABLE Input)", true));
        assert!(!virtual_endpoint("CABLE Output (VB-Audio)", true));
        assert!(virtual_endpoint(
            "2- CABLE Input (VB-Audio Virtual Cable)",
            true
        ));
        assert!(virtual_endpoint("Hi-Fi Cable Output", false));
        assert!(virtual_endpoint("Studio Input (VB-Audio custom)", true));
    }

    #[test]
    fn pairs_each_virtual_render_with_its_recording_endpoint() {
        let devices = Devices {
            cables: vec![
                "CABLE In 16ch (VB-Audio Virtual Cable)".into(),
                "CABLE Input (VB-Audio Virtual Cable)".into(),
                "CABLE-A Input (VB-Audio Virtual Cable)".into(),
            ],
            captures: vec![
                "CABLE Output (VB-Audio Virtual Cable)".into(),
                "CABLE-A Output (VB-Audio Virtual Cable)".into(),
            ],
            ..Default::default()
        };
        assert_eq!(
            devices.capture_for("CABLE Input (VB-Audio Virtual Cable)"),
            Some("CABLE Output (VB-Audio Virtual Cable)")
        );
        assert_eq!(
            devices.capture_for("CABLE In 16ch (VB-Audio Virtual Cable)"),
            None
        );
        assert_eq!(
            devices.capture_for("CABLE-A Input (VB-Audio Virtual Cable)"),
            Some("CABLE-A Output (VB-Audio Virtual Cable)")
        );
        // The user's real case: 16ch has no pair, so CABLE Input is chosen.
        assert_eq!(
            devices.preferred_cable().map(String::as_str),
            Some("CABLE Input (VB-Audio Virtual Cable)")
        );
    }

    #[test]
    fn endpoint_normalizer_ignores_numbering_and_virtual_suffix() {
        assert_eq!(
            normalize_endpoint("razer Auriculares (2- Realtek(R) Audio)"),
            normalize_endpoint("razer Auriculares (Realtek(R) Audio)")
        );
        assert_eq!(
            normalize_endpoint("razer Auriculares (2- Realtek(R) Audio)"),
            "razer auriculares (realtek(r) audio)"
        );
        assert_eq!(
            normalize_endpoint("CABLE Input (VB-Audio Virtual Cable)"),
            "cable input"
        );
        assert_eq!(
            normalize_endpoint("CABLE In 16ch (VB-Audio Virtual Cable)"),
            "cable in 16ch"
        );
        assert_eq!(
            normalize_endpoint("Altavoces (2- Realtek(R) Audio)"),
            "altavoces (realtek(r) audio)"
        );
    }

    #[test]
    fn alternative_output_must_be_unique_and_distinct_from_monitor() {
        let mut devices = Devices {
            monitors: vec!["Ruta alternativa".into()],
            ..Default::default()
        };
        let mut config = Audio::default();
        assert_eq!(devices.selected_output(&config), None);
        config.cable = "Ruta alternativa".into();
        assert_eq!(devices.selected_output(&config), Some("Ruta alternativa"));
        config.monitor_device.clone_from(&config.cable);
        assert_eq!(devices.selected_output(&config), None);
        config.monitor_device.clear();
        devices.monitors.push(config.cable.clone());
        assert_eq!(devices.selected_output(&config), None);
    }
}
