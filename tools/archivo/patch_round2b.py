from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """            let index = index.max(0) as usize;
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
                    6 | 7 => ui.invoke_select_preset(owner - 6, index as i32),
                    8 => {
                        let kind = ui.get_manage_kind();
                        ui.invoke_select_preset(kind, index as i32);
                    }
                    other => {
                        if let Ok(current) = state.try_borrow() {
                            crate::diagnostics::log(&current.path, &format!("Owner de desplegable desconocido: {other}"));
                        }
                    }
                }
            });
"""
new = """            let index = index.max(0) as usize;
            // Un solo salto: queue_theme ya programa el Timer que aplica el tema.
            match owner {
                0 => queue_theme(&ui, &state, |p| p.theme = Some(index)),
                1 => queue_theme(&ui, &state, |p| p.variant = Some(index)),
                2 => queue_theme(&ui, &state, |p| p.accent = Some(index)),
                3..=5 => ui.invoke_device_changed(owner - 3, index as i32),
                6 | 7 => ui.invoke_select_preset(owner - 6, index as i32),
                8 => {
                    let kind = ui.get_manage_kind();
                    ui.invoke_select_preset(kind, index as i32);
                }
                other => {
                    if let Ok(current) = state.try_borrow() {
                        crate::diagnostics::log(&current.path, &format!("Owner de desplegable desconocido: {other}"));
                    }
                }
            }
"""
assert old in t
p.write_text(t.replace(old, new, 1), encoding="utf-8")
print("b2 ok")
