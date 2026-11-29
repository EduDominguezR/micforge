use crate::{config::Config, Studio, Theme};
use slint::{Color, ComponentHandle, Image, ModelRc, SharedString};
use std::path::Path;

struct Palette {
    bg: u32,
    panel: u32,
    text: u32,
    quiet: u32,
    line: u32,
    accent: u32,
    secondary: u32,
}

const DARK: Palette = Palette {
    bg: 0x1a1c23,
    panel: 0x242731,
    text: 0xedeff5,
    quiet: 0x9ba1b4,
    line: 0x414555,
    accent: 0xf28468,
    secondary: 0x88c9aa,
};

const LIGHT: Palette = Palette {
    bg: 0xf7f6f2,
    panel: 0xffffff,
    text: 0x2b2d42,
    quiet: 0x5e6277,
    line: 0xd7d4cd,
    accent: 0xe07a5f,
    secondary: 0x81b29a,
};

const NIGHT: Palette = Palette {
    bg: 0x07070c,
    panel: 0x13141a,
    text: 0xf9f9ee,
    quiet: 0xb0b3b6,
    line: 0x23464e,
    accent: 0xfcee0a,
    secondary: 0x00ffff,
};

const ANIME: Palette = Palette {
    bg: 0x1a0b2e,
    panel: 0x21132e,
    text: 0xffeff9,
    quiet: 0xcab6d4,
    line: 0x6a3275,
    accent: 0xff2e88,
    secondary: 0x00e5ff,
};

const GAMER: Palette = Palette {
    bg: 0x050505,
    panel: 0x181a1f,
    text: 0xf4f7fe,
    quiet: 0xa1aaba,
    line: 0x383d47,
    accent: 0xe5ff00,
    secondary: 0x00f0ff,
};

const VARIANTS: [&[&str]; 3] = [
    &["Pizarra", "Cálido"],
    &["Night City", "Edgerunners"],
    &["RGB", "Matrix", "Sangre"],
];

pub fn model<T: Clone + 'static>(values: Vec<T>) -> ModelRc<T> {
    ModelRc::from(values.as_slice())
}
pub fn strings(values: impl IntoIterator<Item = impl AsRef<str>>) -> ModelRc<SharedString> {
    model(
        values
            .into_iter()
            .map(|value| SharedString::from(value.as_ref()))
            .collect(),
    )
}
pub(super) fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | rgb)
}

pub(super) fn luminance(color: Color) -> f64 {
    let linear = |channel| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.red()) + 0.7152 * linear(color.green()) + 0.0722 * linear(color.blue())
}

fn contrasting_text(background: Color) -> Color {
    let y = luminance(background) + 0.05;
    color(if y / 0.05 >= 1.05 / y { 0 } else { 0xffffff })
}

pub fn normalize(config: &mut Config) {
    config.theme = config.theme.min(VARIANTS.len() - 1);
    config.variant = if config.theme == 1 {
        usize::from(config.variant == 1)
    } else {
        config.variant.min(VARIANTS[config.theme].len() - 1)
    };
    if config.theme_schema == 0 {
        config.accent = [0, 2, 1].get(config.accent).copied().unwrap_or(0);
        config.theme_schema = 1;
    }
    config.accent = config.accent.min(2);
}

pub fn apply(ui: &Studio, config: &Config, root: &Path, refresh_art: bool) {
    let palette = match (config.theme, config.variant) {
        (0, 0) => Palette {
            accent: [0xff6b9a, 0x4c8dff, 0x3ddc97][config.accent],
            ..DARK
        },
        (0, _) => Palette {
            accent: [0xff6b9a, 0x4c8dff, 0x3ddc97][config.accent],
            ..LIGHT
        },
        (1, 1) => Palette {
            accent: [0xff2e88, 0x00e5ff, 0x7b2ff7][config.accent],
            ..ANIME
        },
        (1, _) => Palette {
            accent: [0xfcee0a, 0xe60012, 0x1e6bff][config.accent],
            secondary: if config.accent == 2 {
                0x4b5a2a
            } else {
                0x00f0ff
            },
            bg: if config.accent == 1 {
                0x050505
            } else {
                0x0a0a0f
            },
            ..NIGHT
        },
        (2, 1) => Palette {
            accent: 0x7cff4d,
            secondary: 0x00ffa3,
            ..GAMER
        },
        (2, 2) => Palette {
            accent: 0xff3b3b,
            secondary: 0xff9a3d,
            ..GAMER
        },
        _ => GAMER,
    };
    let theme = ui.global::<Theme>();
    theme.set_bg(color(palette.bg));
    theme.set_menu_bg(color(if config.theme == 0 && config.variant == 1 {
        0xfdfcf9
    } else if config.theme == 0 {
        0x202127
    } else if config.theme == 1 && config.variant == 1 {
        0x1a0b2e
    } else if config.theme == 1 {
        0x0f1016
    } else {
        0x0d0f14
    }));
    theme.set_panel(color(palette.panel));
    theme.set_text(color(palette.text));
    theme.set_quiet(color(palette.quiet));
    theme.set_line(color(palette.line));
    theme.set_accent(color(palette.accent));
    let r = ((palette.accent >> 16) & 0xff) as f32 / 255.0;
    let g = ((palette.accent >> 8) & 0xff) as f32 / 255.0;
    let b = (palette.accent & 0xff) as f32 / 255.0;
    let lin = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    theme.set_accent_bright(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) > 0.18);
    theme.set_secondary(color(palette.secondary));
    theme.set_danger(color(match (config.theme, config.variant) {
        (0, 1) => 0xa54531,
        (0, _) => 0xf28468,
        (2, 2) => 0xfff4e8,
        (2, _) => 0xff0055,
        _ => 0xff5677,
    }));
    theme.set_radius(if config.theme == 0 { 26.0 } else { 3.0 });
    theme.set_warm(config.theme == 0 && config.variant == 1);
    theme.set_cut(config.theme != 0);
    theme.set_anime(config.theme == 1 && config.variant == 1);
    theme.set_gamer(config.theme == 2);
    theme.set_primary_text(contrasting_text(theme.get_primary_bg()));
    theme.set_highlight_text(contrasting_text(theme.get_highlight_bg()));
    theme.set_display(
        match (config.theme, config.variant) {
            (0, _) => "Forge Aura",
            (1, 1) => "MicForge Wide",
            (1, _) => "MicForge Tactical",
            _ => "Forge Circuit",
        }
        .into(),
    );
    theme.set_family(
        match config.theme {
            0 => "Forge Aura",
            1 => "MicForge Terminal",
            _ => "Forge Condensed",
        }
        .into(),
    );
    ui.set_theme_index(config.theme as i32);
    ui.set_variants(strings(VARIANTS[config.theme].iter().copied()));
    ui.set_variant_index(config.variant as i32);
    ui.set_accent_index(config.accent as i32);

    if refresh_art {
        theme.set_mark(Image::default());
        theme.set_has_mark(false);
        let folder = root
            .join("assets")
            .join(["minimalist", "cyberpunk", "gamer"][config.theme]);
        let optional = match (config.theme, config.variant) {
            (1, 0) => Some("night-city"),
            (1, 1) => Some("edgerunners"),
            _ => None,
        };
        let names = optional
            .into_iter()
            .flat_map(|name| [format!("{name}.svg"), format!("{name}.png")])
            .chain((config.theme != 1).then(|| "mark.svg".to_owned()));
        for path in names.map(|name| folder.join(name)) {
            if !path
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.len() <= 256 * 1024)
            {
                continue;
            }
            if let Ok(mark) = Image::load_from_path(&path) {
                if mark.size().width <= 512 && mark.size().height <= 512 {
                    theme.set_mark(mark);
                    theme.set_has_mark(true);
                    break;
                }
            }
        }
        if !theme.get_has_mark() {
            let bytes: &[u8] = match config.theme {
                1 if config.variant == 1 => include_bytes!("../../assets/cyberpunk/forge-edge.svg"),
                1 => include_bytes!("../../assets/cyberpunk/forge-night.svg"),
                2 => include_bytes!("../../assets/gamer/mark.svg"),
                _ => include_bytes!("../../assets/minimalist/mark.svg"),
            };
            if let Ok(mark) = Image::load_from_svg_data(bytes) {
                theme.set_mark(mark);
                theme.set_has_mark(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_old_accent_only_once() {
        for (old, expected) in [(0, 0), (1, 2), (2, 1), (usize::MAX, 0)] {
            let mut config: Config = toml::from_str(&format!("accent = {old}")).unwrap_or(Config {
                accent: old,
                ..Config::default()
            });
            assert_eq!(config.theme_schema, 0);
            normalize(&mut config);
            assert_eq!(config.accent, expected);
            assert_eq!(config.theme_schema, 1);
            let mut config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
            normalize(&mut config);
            assert_eq!(config.accent, expected);
        }
    }

    #[test]
    fn bounds_modern_theme_fields() {
        let mut config = Config {
            theme: usize::MAX,
            variant: usize::MAX,
            accent: usize::MAX,
            theme_schema: 1,
            ..Config::default()
        };
        normalize(&mut config);
        assert_eq!((config.theme, config.variant, config.accent), (2, 2, 2));
    }

    #[test]
    fn maps_legacy_and_invalid_cyberpunk_variants_to_night_city() {
        for (old, expected) in [(0, 0), (1, 1), (2, 0), (3, 0), (usize::MAX, 0)] {
            let mut config = Config {
                theme: 1,
                variant: old,
                ..Config::default()
            };
            normalize(&mut config);
            assert_eq!(config.variant, expected);
        }
        let mut gamer = Config {
            theme: 2,
            variant: 2,
            ..Config::default()
        };
        normalize(&mut gamer);
        assert_eq!(gamer.variant, 2);
    }
}
