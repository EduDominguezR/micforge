from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = """                    let interval =
                        Duration::from_millis(if ui.get_running() || ui.get_theme_index() == 1 {
                            33
                        } else {
                            67
                        });
"""
new = """                    let animating = state.boot.is_some()
                        || state.feedback.is_some()
                        || state.preview_until.is_some()
                        || state.clip_until.is_some()
                        || state.glitch_until.is_some();
                    let interval = Duration::from_millis(if ui.get_running() || animating {
                        33
                    } else if ui.get_theme_index() == 1 {
                        67
                    } else {
                        100
                    });
"""
assert old in t
p.write_text(t.replace(old, new, 1), encoding="utf-8")
print("cadence ok")
