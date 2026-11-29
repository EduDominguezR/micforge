#[cfg(any(windows, test))]
mod buffer;
use crate::config::Audio;

#[cfg(not(windows))]
pub const GUIDE: &str = "https://vb-audio.com/Cable/";

#[cfg(any(windows, test))]
pub(crate) fn virtual_endpoint(name: &str, playback: bool) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let label = lower.split(" (").next().unwrap_or(&lower);
    let labels: &[&str] = if playback {
        &[
            "cable input",
            "cable-a input",
            "cable-b input",
            "cable in 16ch",
        ]
    } else {
        &[
            "cable output",
            "cable-a output",
            "cable-b output",
            "cable out 16ch",
        ]
    };
    labels.contains(&label)
}

#[derive(Default)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub cables: Vec<String>,
    pub monitors: Vec<String>,
    pub default_input: Option<String>,
}

impl Devices {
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
    }
}
