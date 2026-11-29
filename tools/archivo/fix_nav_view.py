from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """    callback!(on_change_config_open, |state, ui, enabled| {
        state.config.config_open = enabled;
        ui.set_config_open(enabled);
        state.touch();
    });
"""
new = """    callback!(on_change_config_open, |state, ui, enabled| {
        state.config.config_open = enabled;
        ui.set_config_open(enabled);
        ui.global::<Navigation>().set_view(if enabled { 1 } else { 0 });
        state.touch();
    });
"""
assert old in t
t = t.replace(old, new, 1)
old2 = """        ui.set_show_presets(true);
    });
"""
new2 = """        ui.set_show_presets(true);
        ui.global::<Navigation>().set_view(2);
    });
"""
assert old2 in t
t = t.replace(old2, new2, 1)
old3 = """            } else if ui.get_show_presets() {
                ui.set_show_presets(false);
            }
"""
new3 = """            } else if ui.get_show_presets() {
                ui.set_show_presets(false);
            }
            ui.global::<Navigation>().set_view(0);
"""
assert old3 in t
t = t.replace(old3, new3, 1)
p.write_text(t, encoding="utf-8")
print("ok")
