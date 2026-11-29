from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\preset_ui.rs")
t = p.read_text(encoding="utf-8")
anchor = "impl State {\n"
helper = r'''/// Etiquetas solo de visualización: las claves guardadas no cambian.
fn display_label(kind: Kind, name: &str, theme: usize, variant: usize) -> String {
    if theme != 1 || (name == "Personalizado" && !matches!(kind, Kind::Mic)) {
        if name == "Personalizado" && theme == 1 && variant == 1 {
            return "カスタム // CUSTOM".into();
        }
        return name.to_string();
    }
    let upper = match (kind, name) {
        (Kind::Eq, "Personalizado") => "CUSTOM",
        (Kind::Eq, "Plano") => "FLAT // BYPASS",
        (Kind::Eq, "Voz clara") => "CLEAR COMMS",
        (Kind::Eq, "Streaming cálido") => "WARM STREAM",
        (Kind::Eq, "Podcast/locución") => "BROADCAST",
        (Kind::Eq, "Micrófono oscuro o apagado") => "DULL MIC FIX",
        (Kind::Eq, "Laptop/auriculares") => "LAPTOP FIX",
        (Kind::Eq, "Competitivo") => "COMBAT COMMS",
        (Kind::Eq, "Reducir sibilancia") => "DE-ESSER",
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

'''
assert anchor in t
t = t.replace(anchor, helper + anchor, 1)
old = """            let names =
                strings(std::iter::once("Personalizado").chain(entries.iter().map(Preset::name)));
"""
new = """            let names = strings(
                std::iter::once("Personalizado")
                    .chain(entries.iter().map(Preset::name))
                    .map(|name| display_label(kind, name, self.config.theme, self.config.variant)),
            );
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("labels ok")
