from pathlib import Path
p = Path(r"C:\mfbuild\src\ui\app.slint")
t = p.read_text(encoding="utf-8")
start = t.index("    // Avanzado: panel superpuesto")
anchor = "        VerticalLayout {\n                             spacing: 10px;"
i = t.index(anchor, start)
t = t[:i] + "        if root.config-open: VerticalLayout {\n                             spacing: 10px;" + t[i + len(anchor):]
p.write_text(t, encoding="utf-8")
print("advanced2 ok")
