from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
t = t.replace("use crate::{audio, config, dsp, Dropdown, Studio, Theme};",
              "use crate::{audio, config, dsp, Dropdown, Navigation, Studio, Theme};", 1)
anchor = """    // Única conexión del callback global del dropdown con la cola de mensajes.
"""
addition = """    // Salida única de los overlays: botón Volver, Esc y Alt+←.
    {
        let weak = ui.as_weak();
        ui.on_nav_back(move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_config_open() {
                let _ = ui.invoke_change_config_open(false);
            } else if ui.get_show_presets() {
                ui.set_show_presets(false);
            }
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
""" + anchor
assert anchor in t
t = t.replace(anchor, addition, 1)
timer_anchor = """            apply_pending(&ui, &timer_state);
            if ui.global::<Dropdown>().get_open() {
"""
new_timer = """            apply_pending(&ui, &timer_state);
            let view = if ui.get_config_open() { 1 } else if ui.get_show_presets() { 2 } else { 0 };
            ui.global::<Navigation>().set_view(view);
            if ui.global::<Dropdown>().get_open() {
"""
assert timer_anchor in t
t = t.replace(timer_anchor, new_timer, 1)
p.write_text(t, encoding="utf-8")
print("nav rust ok")
