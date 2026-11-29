from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\dropdown.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("    in-out property <bool> open;\n",
              "    in-out property <bool> open;\n    in-out property <bool> scrim-armed: false;\n", 1)
t = t.replace("        root.open = true;\n", "        root.open = true;\n        root.scrim-armed = false;\n", 1)
t = t.replace("        root.open = false;\n        root.focus-request += 1;\n",
              "        root.open = false;\n        root.scrim-armed = false;\n        root.focus-request += 1;\n", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
t = t.replace("        TouchArea {\n            clicked => { Dropdown.close(); }",
              "        TouchArea {\n            enabled: Dropdown.scrim-armed;\n            clicked => { Dropdown.close(); }", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
anchor = "            apply_pending(&ui, &timer_state);\n"
t = t.replace(anchor, anchor + """            if ui.global::<Dropdown>().get_open() {
                ui.global::<Dropdown>().set_scrim_armed(true);
            }
""", 1)
p.write_text(t, encoding="utf-8")
print("scrim ok")
