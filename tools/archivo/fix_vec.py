from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\mod.rs")
t = p.read_text(encoding="utf-8")
old = "slint::ModelRc::from(vec![\n                        slint::SharedString::from(\"Personalizado\"),"
new = "slint::ModelRc::from([\n                        slint::SharedString::from(\"Personalizado\"),"
assert old in t
p.write_text(t.replace(old, new, 1), encoding="utf-8")
print("ok")
