//! Comprueba las métricas y nombres internos de las fuentes empaquetadas sin
//! añadir dependencias: basta con leer `head`, `maxp`, `hhea`, `hmtx`, `cmap`
//! y `name` del propio TTF.

use std::{fs, path::PathBuf};

struct Font {
    data: Vec<u8>,
    tables: Vec<([u8; 4], usize, usize)>,
}

impl Font {
    fn load(name: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets/fonts")
            .join(name);
        let data = fs::read(&path).unwrap_or_else(|error| {
            panic!("no se pudo leer {}: {error}", path.display());
        });
        assert!(data.len() > 12, "{name}: archivo demasiado corto");
        let count = be16(&data, 4) as usize;
        let mut tables = Vec::with_capacity(count);
        for index in 0..count {
            let record = 12 + index * 16;
            let tag = [
                data[record],
                data[record + 1],
                data[record + 2],
                data[record + 3],
            ];
            let offset = be32(&data, record + 8) as usize;
            let length = be32(&data, record + 12) as usize;
            assert!(
                offset + length <= data.len(),
                "{name}: tabla {:?} fuera de rango",
                std::str::from_utf8(&tag).unwrap_or("????")
            );
            tables.push((tag, offset, length));
        }
        Self { data, tables }
    }

    fn table(&self, tag: &[u8; 4]) -> &[u8] {
        let (_, offset, length) = self
            .tables
            .iter()
            .find(|(candidate, _, _)| candidate == tag)
            .unwrap_or_else(|| panic!("falta la tabla {:?}", std::str::from_utf8(tag)));
        &self.data[*offset..*offset + *length]
    }

    fn units_per_em(&self) -> u16 {
        be16(self.table(b"head"), 18)
    }

    fn glyph_count(&self) -> u16 {
        be16(self.table(b"maxp"), 4)
    }

    fn glyph(&self, character: u32) -> Option<u16> {
        let cmap = self.table(b"cmap");
        let count = be16(cmap, 2) as usize;
        for index in 0..count {
            let record = 4 + index * 8;
            let platform = be16(cmap, record);
            let encoding = be16(cmap, record + 2);
            if !matches!((platform, encoding), (3, 1) | (3, 10) | (0, _)) {
                continue;
            }
            let offset = be32(cmap, record + 4) as usize;
            let subtable = &cmap[offset..];
            if be16(subtable, 0) != 4 {
                continue;
            }
            if let Some(glyph) = glyph_from_format4(subtable, character).filter(|&glyph| glyph != 0)
            {
                return Some(glyph);
            }
        }
        None
    }

    fn advance(&self, glyph: u16) -> u16 {
        let metrics = be16(self.table(b"hhea"), 34) as usize;
        assert!(metrics > 0, "hhea sin métricas horizontales");
        let hmtx = self.table(b"hmtx");
        let index = usize::from(glyph).min(metrics - 1);
        be16(hmtx, index * 4)
    }

    fn name(&self, name_id: u16) -> Option<String> {
        let name = self.table(b"name");
        let count = be16(name, 2) as usize;
        let strings = be16(name, 4) as usize;
        for index in 0..count {
            let record = 6 + index * 12;
            let platform = be16(name, record);
            let encoding = be16(name, record + 2);
            let language = be16(name, record + 4);
            let id = be16(name, record + 6);
            if id != name_id {
                continue;
            }
            let length = be16(name, record + 8) as usize;
            let offset = be16(name, record + 10) as usize;
            if platform == 3 && matches!(encoding, 1 | 10) && language == 0x409 {
                let start = strings + offset;
                let bytes = name.get(start..start + length)?;
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes(*pair))
                    .collect();
                return Some(String::from_utf16_lossy(&units));
            }
        }
        None
    }

    fn family(&self) -> String {
        self.name(1).expect("la fuente no declara family")
    }

    fn subfamily(&self) -> String {
        self.name(2).expect("la fuente no declara subfamily")
    }
}

fn be16(data: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([data[offset], data[offset + 1]])
}

fn be32(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn glyph_from_format4(subtable: &[u8], character: u32) -> Option<u16> {
    if character > 0xFFFF {
        return None;
    }
    let character = character as u16;
    let segments = be16(subtable, 6) as usize / 2;
    let end_codes = 14;
    let start_codes = end_codes + segments * 2 + 2;
    let deltas = start_codes + segments * 2;
    let range_offsets = deltas + segments * 2;
    for segment in 0..segments {
        let end = be16(subtable, end_codes + segment * 2);
        if character > end {
            continue;
        }
        let start = be16(subtable, start_codes + segment * 2);
        if character < start {
            return Some(0);
        }
        let delta = be16(subtable, deltas + segment * 2) as i32;
        let range = be16(subtable, range_offsets + segment * 2) as usize;
        let glyph = if range == 0 {
            (i32::from(character) + delta) & 0xFFFF
        } else {
            let address = range_offsets + segment * 2 + range + 2 * usize::from(character - start);
            let raw = be16(subtable, address) as i32;
            if raw == 0 {
                0
            } else {
                (raw + delta) & 0xFFFF
            }
        };
        return Some(glyph as u16);
    }
    None
}

#[test]
fn forge_aura_space_advance_is_at_least_0_22_em() {
    for weight in [500, 700] {
        let font = Font::load(&format!("plusjakartasans-{weight}.ttf"));
        let em = f64::from(font.units_per_em());
        let space = font
            .glyph(u32::from(' '))
            .unwrap_or_else(|| panic!("Forge Aura {weight} no tiene U+0020"));
        let nbsp = font
            .glyph(0xA0)
            .unwrap_or_else(|| panic!("Forge Aura {weight} no tiene U+00A0"));
        let advance = f64::from(font.advance(space));
        assert!(
            advance / em >= 0.22,
            "Forge Aura {weight}: el espacio mide {advance} / {em} = {:.3} em; \
             «Ganancia ambiental» quedaría pegada",
            advance / em
        );
        assert_eq!(
            font.advance(nbsp),
            font.advance(space),
            "Forge Aura {weight}: U+00A0 debe compartir el avance del espacio"
        );
    }
}

#[test]
fn bundled_fonts_keep_their_internal_family_and_weight() {
    let expected = [
        ("plusjakartasans-500.ttf", "Forge Aura", "Medium"),
        ("plusjakartasans-700.ttf", "Forge Aura", "Bold"),
        ("spacegrotesk-500.ttf", "Forge Reading", "Medium"),
        ("spacegrotesk-600.ttf", "Forge Reading", "SemiBold"),
        ("teko-500.ttf", "Forge Numeric", "Medium"),
        ("teko-600.ttf", "Forge Numeric", "SemiBold"),
        ("barlowcondensed-600.ttf", "Forge Condensed", "SemiBold"),
        ("barlowcondensed-700.ttf", "Forge Condensed", "Bold"),
        ("chakrapetch-500.ttf", "Forge Circuit", "Medium"),
        ("chakrapetch-700.ttf", "Forge Circuit", "Bold"),
        ("cyber-mono.ttf", "MicForge Terminal", "Regular"),
        ("cyber-orbitron.ttf", "MicForge Wide", "Bold"),
        ("cyber-rajdhani.ttf", "MicForge Tactical", "Bold"),
        ("cyber-jp.ttf", "MicForge Kana", "Bold"),
    ];
    for (file, family, weight) in expected {
        let font = Font::load(file);
        assert_eq!(font.family(), family, "{file}: family interna");
        assert_eq!(font.subfamily(), weight, "{file}: peso interno");
        assert!(font.units_per_em() >= 1000, "{file}: unitsPerEm inválido");
        assert!(font.glyph_count() > 0, "{file}: sin glifos");
    }
}
