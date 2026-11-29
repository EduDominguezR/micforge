from pathlib import Path

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("export { Theme }", "export { Theme, Dropdown }", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("use crate::{audio, config, dsp, Studio, Theme};",
              "use crate::{audio, config, dsp, Dropdown, Studio, Theme};", 1)

# close dropdown then refresh display labels when theme changes
t = t.replace("    theme::apply(ui, &config, &assets, refresh);\n",
              "    ui.global::<Dropdown>().set_open(false);\n    theme::apply(ui, &config, &assets, refresh);\n", 1)
t = t.replace("    if theme_changed {\n        ui.set_startup(\"\".into());\n    }\n",
              "    if theme_changed {\n        ui.set_startup(\"\".into());\n    }\n    if let Ok(current) = state.try_borrow() {\n        current.refresh_presets(ui);\n    }\n", 1)

anchor = """    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_accent_changed(move |index| {
"""
assert anchor in t
insert = """    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_dropdown_picked(move |owner, index| {
            let Some(ui) = weak.upgrade() else { return };
            let index = index.max(0) as usize;
            let weak = ui.as_weak();
            let state = state.clone();
            // La lista ya se cerró en Slint; aplicamos en el siguiente tick.
            Timer::single_shot(Duration::ZERO, move || {
                let Some(ui) = weak.upgrade() else { return };
                match owner {
                    0 => queue_theme(&ui, &state, |p| p.theme = Some(index)),
                    1 => queue_theme(&ui, &state, |p| p.variant = Some(index)),
                    2 => queue_theme(&ui, &state, |p| p.accent = Some(index)),
                    3..=5 => ui.invoke_device_changed(owner - 3, index as i32),
                    6 | 7 => ui.invoke_select_preset((owner - 6) as i32, index as i32),
                    8 => {
                        let kind = ui.get_manage_kind();
                        ui.invoke_select_preset(kind, index as i32);
                    }
                    _ => {}
                }
            });
        });
    }
""" + anchor
t = t.replace(anchor, insert, 1)
p.write_text(t, encoding="utf-8")
print("rust1 ok")
