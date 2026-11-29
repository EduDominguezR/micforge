from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
s = "    fn mouse_click_opens_each_visible_owner() {"
i = t.index(s)
j = t.index("        ui.set_eq_presets", i)
add = '        ui.set_variants(strings(["Pizarra", "Cálido"]));\n'
t = t[:j] + add + t[j:]
p.write_text(t, encoding="utf-8")
print("ok")
