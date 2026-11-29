from pathlib import Path

# F1: cola de tema independiente del RefCell principal con reintento
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """fn queue_theme(ui: &Studio, state: &Rc<RefCell<State>>, change: impl FnOnce(&mut PendingTheme)) {
    let Ok(mut current) = state.try_borrow_mut() else {
        return;
    };
    change(&mut current.pending);
    drop(current);
    let weak = ui.as_weak();
    let state = state.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            apply_pending(&ui, &state);
        }
    });
}
"""
new = """fn queue_theme(ui: &Studio, state: &Rc<RefCell<State>>, change: impl FnOnce(&mut PendingTheme)) {
    let mut pending = PendingTheme::default();
    change(&mut pending);
    queue_pending(ui, state, pending, 0);
}

fn queue_pending(ui: &Studio, state: &Rc<RefCell<State>>, pending: PendingTheme, attempt: u32) {
    let merged = match state.try_borrow_mut() {
        Ok(mut current) => {
            let p = &mut current.pending;
            p.theme = pending.theme.or(p.theme);
            p.variant = pending.variant.or(p.variant);
            p.accent = pending.accent.or(p.accent);
            true
        }
        Err(_) if attempt < 3 => false,
        Err(_) => {
            if let Ok(current) = state.try_borrow() {
                crate::diagnostics::log(&current.path, "Cambio de tema descartado: estado ocupado");
            }
            return;
        }
    };
    if !merged {
        let weak = ui.as_weak();
        let state = state.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(ui) = weak.upgrade() {
                queue_pending(&ui, &state, pending, attempt + 1);
            }
        });
        return;
    }
    let weak = ui.as_weak();
    let state = state.clone();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            apply_pending(&ui, &state);
        }
    });
}
"""
assert old in t
t = t.replace(old, new, 1)
# F3: registrar owner desconocido
t = t.replace("                    _ => {}\n",
              "                    other => {\n"
              "                        if let Ok(current) = state.try_borrow() {\n"
              "                            crate::diagnostics::log(&current.path, &format!(\"Owner de desplegable desconocido: {other}\"));\n"
              "                        }\n"
              "                    }\n", 1)
p.write_text(t, encoding="utf-8")

# F6: constantes únicas de lista
p = Path(r"C:\mfbuild\src\ui\dropdown.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    in-out property <length> offset;\n",
              "    in-out property <length> offset;\n"
              "    out property <length> row-h: 30px;\n"
              "    out property <int> max-rows: 6;\n", 1)
t = t.replace("root.highlighted * 30px - 60px, root.model.length * 30px - min(root.model.length, 6) * 30px",
              "root.highlighted * root.row-h - 2px * root.row-h, root.model.length * root.row-h - min(root.model.length, root.max-rows) * root.row-h")
t = t.replace("min(items.length * 30px - 60px, items.length * 30px - min(items.length, 6) * 30px)",
              "min(items.length * root.row-h - 2px * root.row-h, items.length * root.row-h - min(items.length, root.max-rows) * root.row-h)")
t = t.replace("min(root.highlighted * 30px - 60px, items.length * 30px - min(items.length, 6) * 30px)",
              "min(root.highlighted * root.row-h - 2px * root.row-h, items.length * root.row-h - min(items.length, root.max-rows) * root.row-h)")
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("property <int> dropdown-rows: min(Dropdown.model.length, 6);",
              "property <int> dropdown-rows: min(Dropdown.model.length, Dropdown.max-rows);")
t = t.replace("root.dropdown-rows * 30px + 8px", "root.dropdown-rows * Dropdown.row-h + 8px")
p.write_text(t, encoding="utf-8")
print("phase3 ok")
