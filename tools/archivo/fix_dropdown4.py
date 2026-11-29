from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
anchor = """            });
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_accent_changed(move |index| {
"""
addition = """            });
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
"""
assert anchor in t
p.write_text(t.replace(anchor, addition, 1), encoding="utf-8")
print("patch4 ok")
